use security_framework::os::macos::keychain::SecKeychain;

fn main() {
    let kc = SecKeychain::default().unwrap();
    match kc.set_generic_password("gatomia_sec", "api_key_sec", b"secret") {
        Ok(_) => println!("Successfully set generic password"),
        Err(e) => println!("Error setting generic password: {:?}", e),
    }
}
