//! Hooks for tests and pictures: environment variables named `BOSCO_...`, in
//! the browser also in the address of the page. They used to begin with
//! `TRYP_`; scripts and links with the old names still work.
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use ::std::env::VarError;
use ::std::ffi::OsString;

const NEW: &str = "BOSCO_";
const OLD: &str = "TRYP_";

/// Variables with the same beginning that are no hooks.
const OTHERS: [&str; 7] = ["BOSCO_UPDATE_URL", "BOSCO_UPDATE_REPO", "BOSCO_SAVE_DIR", "BOSCO_INSTALL_DIR", "BOSCO_WEB_BIND", "BOSCO_BUILD_INFO", "BOSCO_CHANGES"];

fn old(name: &str) -> String {
    name.replacen(NEW, OLD, 1)
}

pub fn var(name: &str) -> Result<String, VarError> {
    std::env::var(name).or_else(|_| std::env::var(old(name)))
}

pub fn var_os(name: &str) -> Option<OsString> {
    std::env::var_os(name).or_else(|| std::env::var_os(old(name).as_str()))
}

/// Is a variable of this name a hook?
pub fn is_one(name: &str) -> bool {
    name.starts_with(OLD) || name.starts_with(NEW) && !OTHERS.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hooks_have_a_new_and_an_old_name() {
        // (names nobody else asks for)
        unsafe {
            std::env::set_var("TRYP_HOOKTEST_A", "1");
            std::env::set_var("TRYP_HOOKTEST_B", "old");
            std::env::set_var("BOSCO_HOOKTEST_B", "new");
        }
        assert_eq!(var("BOSCO_HOOKTEST_A").as_deref(), Ok("1"));
        assert_eq!(var("BOSCO_HOOKTEST_B").as_deref(), Ok("new"));
        assert!(var_os("BOSCO_HOOKTEST_A").is_some() && var_os("BOSCO_HOOKTEST_C").is_none() && var("BOSCO_HOOKTEST_C").is_err());
        assert!(is_one("TRYP_WIDX") && is_one("BOSCO_WIDX") && !is_one("BOSCO_SAVE_DIR") && !is_one("HOME"));
    }
}
