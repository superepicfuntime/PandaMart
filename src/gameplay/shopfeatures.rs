//! Feature gates for catalog entries and runtime work. Existing saves stay readable.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Feature { Homes, Garages, Businesses, Empire, Vehicles, Furniture, Pets, Guards, Bribes, Medical, Concierge, Rides, Dealer }

impl Feature {
    pub(crate) const ALL: [Self; 13] = [Self::Homes, Self::Garages, Self::Businesses, Self::Empire, Self::Vehicles, Self::Furniture, Self::Pets, Self::Guards, Self::Bribes, Self::Medical, Self::Concierge, Self::Rides, Self::Dealer];

    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Homes => "homes", Self::Garages => "garages", Self::Businesses => "businesses",
            Self::Empire => "empire", Self::Vehicles => "vehicles", Self::Furniture => "furniture",
            Self::Pets => "pets", Self::Guards => "bodyguards", Self::Bribes => "bribes",
            Self::Medical => "medical", Self::Concierge => "concierge", Self::Rides => "rides", Self::Dealer => "arms_dealer",
        }
    }

    pub(crate) fn from_key(key: &str) -> Option<Self> { if key == "houses" { Some(Self::Homes) } else { Self::ALL.into_iter().find(|f| f.key() == key) } }

    pub(crate) fn enabled(self) -> bool {
        static ENABLED: std::sync::OnceLock<[bool; 13]> = std::sync::OnceLock::new();
        if cfg!(test) { return true; }
        ENABLED.get_or_init(|| Self::ALL.map(|feature| crate::shopconfig::feature(feature.key())))[self as usize]
    }
}

pub(crate) fn feature(key: u32) -> Option<Feature> {
    use crate::{business, shop, shopconcierge, shopempire, shopentry, shopisland, shoppacks, shoppets, shoprooms, shopstash, shopvalet};
    if key == larp_hle::settings::shop::PANDAMART { return Some(Feature::Businesses); }
    if business::is_business(key) || business::is_privacy(key) { return Some(Feature::Businesses); }
    if shopempire::is_ours(key) { return Some(Feature::Empire); }
    if let Some((_, _, _, empire)) = business::upgrades::detail(key) {
        return Some(if empire { Feature::Empire } else { Feature::Businesses });
    }
    if shoprooms::gallery::KEY == key { return Some(Feature::Garages); }
    if shopentry::is_deed(key) || shop::HOMES.contains(&key) || shopentry::WAYS.iter().any(|w| w.key == key && shopentry::is_home(w)) || key == shopisland::KEY || shopisland::upgrade(key).is_some()
        || matches!(key, shopisland::MARK | shopisland::SELL) || shopstash::is_ours(key) || shoppacks::is_ours(key) && !shoppacks::of_garage(key) {
        return Some(Feature::Homes);
    }
    if shop::HOUSES.contains(&key) || shop::garage_ui::is_ours(key) || key == shoprooms::lot::LOT || shoprooms::lot::is_ours(key)
        || shoprooms::hangar::AIRFIELD == key || shoppacks::of_garage(key) {
        return Some(Feature::Garages);
    }
    if shoprooms::guards::is_ours(key) { return Some(Feature::Guards); }
    if shoprooms::bribes::is_ours(key) { return Some(Feature::Bribes); }
    if key == crate::shop::med::KEY { return Some(Feature::Medical); }
    if shopconcierge::is_ours(key) { return Some(Feature::Concierge); }
    if shoppets::is_ours(key) { return Some(Feature::Pets); }
    if shoprooms::rides::is_ours(key) { return Some(Feature::Rides); }
    if key == shoprooms::dealer::KEY { return Some(Feature::Dealer); }
    if crate::shop::waypoint::DESIGN_OFFICE == key { return Some(Feature::Homes); }
    if let Some(feature) = crate::shop::waypoint::feature(key) { return Some(feature); }
    if shoprooms::yacht::is_ours(key) || shoprooms::cruise::is_ours(key) || vehicle_spec(key) || shopvalet::vehicle_key(key).is_some() {
        return Some(Feature::Vehicles);
    }
    None
}

fn vehicle_spec(key: u32) -> bool {
    static KEYS: std::sync::OnceLock<std::collections::HashSet<u32>> = std::sync::OnceLock::new();
    KEYS.get_or_init(|| include_str!("vehicles.tsv").lines().filter_map(|line| line.split_once('\t'))
        .filter_map(|(id, _)| u32::from_str_radix(id.trim_start_matches("0x"), 16).ok()).collect()).contains(&key)
}

pub(crate) fn allowed(key: u32) -> bool {
    allowed_with(key, Feature::enabled)
}

fn allowed_with(key: u32, enabled: impl Fn(Feature) -> bool) -> bool {
    feature(key).is_none_or(|f| available(f, &enabled))
}

fn available(feature: Feature, enabled: impl Fn(Feature) -> bool) -> bool {
    enabled(feature) && match feature {
        Feature::Empire => enabled(Feature::Businesses),
        Feature::Furniture => enabled(Feature::Homes),
        _ => true,
    }
}

pub(crate) fn runtime(feature: Feature) -> bool { available(feature, Feature::enabled) }

pub(crate) fn furniture() -> bool { runtime(Feature::Furniture) }

pub(crate) fn phone_tabs() -> [bool; 4] {
    phone_tabs_with(runtime)
}

fn phone_tabs_with(enabled: impl Fn(Feature) -> bool) -> [bool; 4] {
    [enabled(Feature::Vehicles),
     enabled(Feature::Homes) || enabled(Feature::Garages) || enabled(Feature::Businesses),
     enabled(Feature::Homes) || enabled(Feature::Guards) || enabled(Feature::Bribes) || enabled(Feature::Medical)
         || enabled(Feature::Concierge) || enabled(Feature::Rides) || enabled(Feature::Dealer),
     enabled(Feature::Pets)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feature_keys_are_unique_and_defaults_are_enabled() {
        assert_eq!(Feature::ALL.len(), 13);
        for feature in Feature::ALL {
            assert_eq!(Feature::from_key(feature.key()), Some(feature));
            assert!(feature.enabled());
        }
        assert_eq!(Feature::from_key("invalid"), None);
    }

    #[test]
    fn feature_settings_are_scoped_and_default_on() {
        assert!(!crate::shopconfig::feature_in("[features]\nhomes=0\nempire=0\n", "homes"));
        assert!(crate::shopconfig::feature_in("[features]\nhomes=0\nempire=0\n", "vehicles"));
        assert!(crate::shopconfig::feature_in("[homes]\nhomes=0\n", "homes"));
        assert!(!crate::shopconfig::feature_in("[features]\nhouses=0\n", "homes"));
        assert_eq!(Feature::from_key("houses"), Some(Feature::Homes));
    }

    #[test]
    fn feature_keys_map_to_catalog_and_management_actions() {
        assert_eq!(feature(0x51957fdf), Some(Feature::Vehicles));
        assert_eq!(feature(crate::shop::med::KEY), Some(Feature::Medical));
        assert_eq!(feature(crate::shoprooms::bribes::CLEAR), Some(Feature::Bribes));
        assert_eq!(feature(crate::shoprooms::hangar::AIRFIELD), Some(Feature::Garages));
        assert_eq!(feature(crate::shopisland::KEY), Some(Feature::Homes));
        assert_eq!(feature(crate::shoprooms::rides::CAR), Some(Feature::Rides));
        assert_eq!(feature(crate::shoprooms::dealer::KEY), Some(Feature::Dealer));
        assert_eq!(feature(crate::shoprooms::gallery::KEY), Some(Feature::Garages));
        assert_eq!(feature(crate::shopentry::BELVILLE), Some(Feature::Homes));
        assert_eq!(feature(crate::shop::HOUSES[0]), Some(Feature::Homes));
        assert_eq!(feature(crate::shopentry::DIABLO_GARAGE), Some(Feature::Garages));
    }

    #[test]
    fn disabled_features_block_their_entries_and_empire_requires_businesses() {
        let disabled = |feature| feature != Feature::Vehicles && feature != Feature::Homes;
        assert!(!allowed_with(0x51957fdf, disabled));
        assert!(!allowed_with(crate::shopisland::KEY, disabled));
        assert!(allowed_with(crate::shop::med::KEY, disabled));
        let empire = crate::shopempire::rows()[0].key;
        assert!(!allowed_with(empire, |f| f != Feature::Businesses));
        assert!(allowed_with(empire, |f| f != Feature::Vehicles));
        assert!(!available(Feature::Furniture, |f| f != Feature::Homes));
        assert!(available(Feature::Furniture, |f| f != Feature::Vehicles));
        assert!(!available(Feature::Furniture, |f| f != Feature::Furniture));
        assert_eq!(phone_tabs_with(|f| f != Feature::Homes), [true, true, true, true]);
        assert_eq!(phone_tabs_with(|f| !matches!(f, Feature::Homes | Feature::Garages | Feature::Businesses | Feature::Pets)), [true, false, true, false]);
        assert_eq!(phone_tabs_with(|f| matches!(f, Feature::Homes | Feature::Vehicles)), [true, true, true, false]);
    }
}
