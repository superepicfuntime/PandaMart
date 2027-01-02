use std::ffi::CStr;

const PRIMARY: &CStr = c"PandaMart.state";
const SECONDARY: &CStr = c"PandaMart.state2";
const CAPACITY: usize = 4096;
const MAX_STATE: usize = 1024 * 1024;
const HEADER: &[u8; 3] = b"PM1";
pub(super) const BAD: i32 = -1;

pub(super) struct Snapshot {
    pub generation: u64,
    pub lines: Option<Vec<String>>,
}

#[derive(Default)]
pub(super) struct Tracker {
    pub generation: Option<u64>,
    published: Option<Vec<String>>,
    warned: bool,
}

impl Tracker {
    pub const fn new() -> Self {
        Self { generation: None, published: None, warned: false }
    }

    pub fn baseline(&mut self, generation: Option<u64>, lines: Vec<String>) {
        self.generation = generation;
        self.published = Some(normalize(&lines));
    }

    pub fn publish(&mut self, generation: u64, lines: &[String]) {
        self.publish_with(generation, lines, crate::shopphonepage::save_get, crate::shopphonepage::save_set);
    }

    fn publish_with(
        &mut self, generation: u64, lines: &[String],
        mut get: impl FnMut(&CStr) -> Result<Option<crate::shopphonepage::SaveBlob>, i32>,
        mut set: impl FnMut(&CStr, u64, &[u8]) -> Result<(), i32>,
    ) {
        if self.generation != Some(generation) { return; }
        let lines = normalize(lines);
        if self.published.as_ref() == Some(&lines) { return; }
        let parts = match encode(&lines) {
            Ok(parts) => parts,
            Err(why) => {
                if !self.warned {
                    tracing::warn!("mod state: VISE story save could not store purchases: {why}");
                    larp_hle::settings::shop::status("PandaMart could not store all purchases in this save. Check phonemod.log.");
                    self.warned = true;
                }
                return;
            }
        };
        if parts[1].is_some() {
            match get(SECONDARY) {
                Ok(Some(blob)) if blob.generation == generation => {}
                Ok(_) => return,
                Err(why) => { self.failure("register overflow", why); return; }
            }
        }
        for (name, data) in [(SECONDARY, parts[1].as_deref()), (PRIMARY, parts[0].as_deref())] {
            let Some(data) = data else { continue; };
            if let Err(why) = set(name, generation, data) {
                self.failure("write", why);
                return;
            }
        }
        if self.warned { tracing::info!("mod state: VISE story-save purchases are being stored again"); }
        self.warned = false;
        tracing::info!("mod state: queued {} purchase-state lines in VISE story save generation {} ({} blob(s))", lines.len(), generation, if parts[1].is_some() { 2 } else { 1 });
        self.published = Some(lines);
    }

    fn failure(&mut self, what: &str, why: i32) {
        if !self.warned {
            tracing::warn!("mod state: VISE story save {what} failed (status {why}); the native save hook remains the fallback");
            larp_hle::settings::shop::status("PandaMart could not store purchases in this save. Check phonemod.log.");
            self.warned = true;
        }
    }
}

fn normalize(lines: &[String]) -> Vec<String> {
    lines.iter().map(|line| super::strip(line)).filter(|line| !line.is_empty()).collect()
}

pub(super) fn get() -> Result<Option<Snapshot>, i32> {
    let Some(primary) = crate::shopphonepage::save_get(PRIMARY)? else { return Ok(None); };
    let Some(data) = primary.data else { return Ok(Some(Snapshot { generation: primary.generation, lines: None })); };
    let data = if data.len() >= 8 && data.starts_with(HEADER) && data[3] == 1 {
        let Some(secondary) = crate::shopphonepage::save_get(SECONDARY)? else { return Ok(None); };
        if secondary.generation != primary.generation { return Ok(None); }
        let mut data = data;
        data.extend(secondary.data.ok_or(BAD)?);
        data
    } else {
        data
    };
    let lines = decode(&data).map_err(|why| {
        tracing::warn!("mod state: VISE story-save purchases could not be read: {why}");
        BAD
    })?;
    Ok(Some(Snapshot { generation: primary.generation, lines: Some(lines) }))
}

fn encode(lines: &[String]) -> Result<[Option<Vec<u8>>; 2], String> {
    let text = lines.join("\n");
    if text.len() > MAX_STATE { return Err("state exceeds 1 MiB".into()); }
    let mut raw = vec![0; zlib_rs::compress_bound(text.len())];
    let (compressed, status) = zlib_rs::compress_slice(&mut raw, text.as_bytes(), zlib_rs::DeflateConfig::new(6));
    if status != zlib_rs::ReturnCode::Ok { return Err("compression failed".into()); }
    let mut data = Vec::with_capacity(8 + compressed.len());
    data.extend_from_slice(HEADER);
    data.push(0);
    data.extend_from_slice(&(text.len() as u32).to_le_bytes());
    data.extend_from_slice(compressed);
    if data.len() <= CAPACITY { return Ok([Some(data), None]); }
    data[3] = 1;
    if data.len() > CAPACITY * 2 { return Err(format!("compressed state needs {} bytes; VISE allows {}", data.len(), CAPACITY * 2)); }
    let second = data.split_off(CAPACITY);
    Ok([Some(data), Some(second)])
}

fn decode(data: &[u8]) -> Result<Vec<String>, String> {
    if data.len() < 8 || !data.starts_with(HEADER) || data[3] > 1 { return Err("invalid PandaMart state header".into()); }
    let len = u32::from_le_bytes(data[4..8].try_into().unwrap()) as usize;
    if len > MAX_STATE { return Err("state exceeds 1 MiB".into()); }
    let mut raw = vec![0; len];
    let (out, status) = zlib_rs::decompress_slice(&mut raw, &data[8..], zlib_rs::InflateConfig::default());
    if status != zlib_rs::ReturnCode::Ok || out.len() != len { return Err("invalid compressed state".into()); }
    let text = String::from_utf8(raw).map_err(|_| "state is not UTF-8")?;
    Ok(text.lines().map(str::to_owned).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn purchases_roundtrip_in_one_blob_and_reject_corruption() {
        assert!(decode(encode(&[]).unwrap()[0].as_ref().unwrap()).unwrap().is_empty());
        let lines = vec!["b 4d4a6161 1 15 0".into(), "h 504d4801".into(), "u 4d4a6161 1".into()];
        let parts = encode(&lines).unwrap();
        assert!(parts[1].is_none());
        assert_eq!(decode(parts[0].as_ref().unwrap()).unwrap(), lines);
        let [first, _] = parts;
        let mut bad = first.unwrap();
        bad[8] ^= 0xff;
        assert!(decode(&bad).is_err());
    }

    #[test]
    fn large_state_spans_both_vise_blobs_without_losing_purchases() {
        let mut lines = vec!["b 4d4a6161 1 15 0".into(), "h 504d4801".into()];
        let mut random = 0x1234_5678u32;
        for _ in 0..1200 {
            random ^= random << 13; random ^= random >> 17; random ^= random << 5;
            lines.push(format!("furniture 504d4801 {random:08x}"));
        }
        let parts = encode(&lines).unwrap();
        assert!(parts[1].is_some());
        assert_eq!(parts[0].as_ref().unwrap().len(), CAPACITY);
        let [first, second] = parts;
        let mut data = first.unwrap();
        data.extend(second.unwrap());
        assert_eq!(decode(&data).unwrap(), lines);
    }

    #[test]
    fn changed_purchases_are_published_once_and_retried_after_a_failure() {
        let mut tracker = Tracker::new();
        tracker.baseline(Some(4), vec!["circle 1".into()]);
        let lines = vec!["circle 1".into(), "b 4d4a6161 1 15 0 # Coffee".into()];
        let mut written = Vec::new();
        tracker.publish_with(3, &lines, |_| panic!("unexpected overflow"), |_, _, _| panic!("stale generation"));
        tracker.publish_with(4, &lines, |_| panic!("unexpected overflow"), |name, generation, data| {
            assert_eq!((name, generation), (PRIMARY, 4));
            assert_eq!(decode(data).unwrap(), normalize(&lines));
            Err(7)
        });
        tracker.publish_with(4, &lines, |_| panic!("unexpected overflow"), |name, _, data| {
            written.push((name.to_owned(), data.to_vec()));
            Ok(())
        });
        tracker.publish_with(4, &lines, |_| panic!("unexpected overflow"), |_, _, _| panic!("duplicate write"));
        assert_eq!(written.len(), 1);
        assert_eq!(written[0].0, PRIMARY);
    }
}
