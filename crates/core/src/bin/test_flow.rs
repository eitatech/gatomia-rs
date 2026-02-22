use keyring::Entry;

fn main() {
    let key = "llm_api_key";
    let keyring_key = if key == "llm_api_key" { "api_key" } else { key };
    
    {
        let entry = Entry::new("gatomia_rs", keyring_key).unwrap();
        println!("Setting password...");
        match entry.set_password("sk-from-rust-test-flow") {
            Ok(_) => println!("Successfully set password."),
            Err(e) => println!("Error setting password: {:?}", e),
        }
    }

    {
        println!("Getting password...");
        let entry = Entry::new("gatomia_rs", keyring_key).unwrap();
        match entry.get_password() {
            Ok(pw) => println!("Successfully retrieved password: {}", pw),
            Err(e) => println!("Error getting password: {:?}", e),
        }
    }
}
