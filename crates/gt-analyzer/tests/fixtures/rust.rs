struct Worker {
    id: u32,
}

impl Worker {
    fn perform_task(&self) {
        println!("Task performed by {}", self.id);
    }
}

fn run_worker() {
    let w = Worker { id: 42 };
    w.perform_task();
}

fn main() {
    run_worker();
}
