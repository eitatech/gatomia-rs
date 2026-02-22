use keyring::Entry;

#[tokio::main]
async fn main() {
    let entry = Entry::new("gatomia", "api_key").unwrap();
    println!("Setting password in tokio thread...");
    match entry.set_password("sk-tested-tokio") {
        Ok(_) => println!("Successfully set password."),
        Err(e) => println!("Error setting password: {:?}", e),
    }

    println!("Getting password in tokio thread...");
    match entry.get_password() {
        Ok(pw) => println!("Successfully retrieved password: {}", pw),
        Err(e) => println!("Error getting password: {:?}", e),
    }
}
