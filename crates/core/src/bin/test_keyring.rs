use keyring::Entry;

fn main() {
    let entry = Entry::new("gatomia", "api_key").unwrap();
    println!("Setting password...");
    match entry.set_password("sk-from-rust-test-script") {
        Ok(_) => println!("Successfully set password."),
        Err(e) => println!("Error setting password: {:?}", e),
    }

    println!("Getting password...");
    match entry.get_password() {
        Ok(pw) => println!("Successfully retrieved password: {}", pw),
        Err(e) => println!("Error getting password: {:?}", e),
    }
}
