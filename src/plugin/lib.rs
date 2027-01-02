//! Windows VISE plugin for the PandaMart and Pandakea phone apps. The plugin
//! resolves native addresses through `src/modsig` and connects shared gameplay
//! in `src/gameplay` to the Windows host adapters and VISE phone shell.
//!
// The mod's files carry test switches and probes a player build never uses.
#![allow(dead_code, unused_imports, clippy::all)]

#[path = "../gameplay/business.rs"]
mod business;
#[path = "../gameplay/modaddr.rs"]
mod modaddr;
#[path = "../gameplay/modsave.rs"]
mod modsave;
#[path = "../gameplay/shoplayout.rs"]
mod shoplayout;
#[path = "../gameplay/shop.rs"]
mod shop;
#[path = "../gameplay/shopbag.rs"]
mod shopbag;
#[path = "../gameplay/shopclock.rs"]
mod shopclock;
#[path = "../gameplay/shopcircle.rs"]
mod shopcircle;
#[path = "../gameplay/shopconcierge.rs"]
mod shopconcierge;
#[path = "../gameplay/shopconfig.rs"]
mod shopconfig;
#[path = "../gameplay/shopfeatures.rs"]
mod shopfeatures;
#[path = "../gameplay/shopempire.rs"]
mod shopempire;
#[path = "../gameplay/shopentry.rs"]
mod shopentry;
#[path = "../gameplay/shopgoto.rs"]
mod shopgoto;
#[path = "../gameplay/shopmap.rs"]
mod shopmap;
#[path = "../gameplay/shopmoney.rs"]
mod shopmoney;
#[path = "../gameplay/shopnames.rs"]
mod shopnames;
#[path = "../gameplay/shopprobe.rs"]
mod shopprobe;
#[path = "../gameplay/shopprompt.rs"]
mod shopprompt;
#[path = "../gameplay/shophud.rs"]
mod shophud;
#[path = "../gameplay/shophudprobe.rs"]
mod shophudprobe;
#[path = "../gameplay/shopphone.rs"]
mod shopphone;
#[path = "../gameplay/shopphonepage.rs"]
mod shopphonepage;
#[path = "../gameplay/shopphotos.rs"]
mod shopphotos;
#[path = "../gameplay/phonegrid.rs"]
mod phonegrid;
#[path = "../gameplay/titlecode.rs"]
mod titlecode;
#[path = "../gameplay/memscan.rs"]
mod memscan;
#[path = "../gameplay/shoprooms.rs"]
mod shoprooms;
#[cfg(test)]
#[path = "../gameplay/shopspacing.rs"]
mod shopspacing;
#[path = "../gameplay/shophome.rs"]
mod shophome;
#[path = "../gameplay/shoppacks.rs"]
mod shoppacks;
#[path = "../gameplay/shoppets.rs"]
mod shoppets;
#[path = "../gameplay/shopisland.rs"]
mod shopisland;
#[path = "../gameplay/shopstash.rs"]
mod shopstash;
#[path = "../gameplay/shopvoice.rs"]
mod shopvoice;
#[path = "../gameplay/shopvalet.rs"]
mod shopvalet;

#[cfg(windows)]
mod folders;
#[cfg(windows)]
mod phonebridge;
mod front;
#[cfg(windows)]
mod vicehook;
#[cfg(windows)]
mod viseplugin;
mod world;
#[cfg(windows)]
mod xinput;

#[cfg(windows)]
use std::ffi::c_void;

#[cfg(windows)]
use windows_sys::Win32::Foundation::HINSTANCE;
#[cfg(windows)]
use windows_sys::Win32::System::LibraryLoader::DisableThreadLibraryCalls;
#[cfg(windows)]
use windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH;

#[cfg(windows)]
#[unsafe(no_mangle)]
extern "system" fn DllMain(module: HINSTANCE, reason: u32, _: *mut c_void) -> i32 {
    if reason == DLL_PROCESS_ATTACH {
        // SAFETY: our own module handle.
        unsafe { DisableThreadLibraryCalls(module) };
        viseplugin::attached();
        front::attach(module as usize);
    }
    1
}
