use security_framework::os::macos::keychain::{SecKeychain, SecPreferencesDomain};

fn main() {
    let kc = SecKeychain::default_for_domain(SecPreferencesDomain::User).unwrap();
    match kc.set_generic_password("gatomia_sec2", "api_key_sec2", b"secret") {
        Ok(_) => println!("Successfully set generic password"),
        Err(e) => println!("Error setting generic password: {:?}", e),
    }

    let (pw, _) = security_framework::os::macos::passwords::find_generic_password(Some(&[kc]), "gatomia_sec2", "api_key_sec2").unwrap();
    println!("Retrieved: {:?}", String::from_utf8_lossy(&pw));
}
