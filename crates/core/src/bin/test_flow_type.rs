use keyring::Entry;

fn main() {
    let entry = Entry::new("gatomia_rs", "api_key").unwrap();
    println!("Credential Type: {:?}", entry);
}
