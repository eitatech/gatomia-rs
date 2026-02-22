package com.example;

public class Database {
    public void connect() {
        System.out.println("Connected");
    }

    public void query(String sql) {
        System.out.println("Executing: " + sql);
    }
}

class App {
    public static void main(String[] args) {
        Database db = new Database();
        db.connect();
        db.query("SELECT * FROM users");
    }
}
