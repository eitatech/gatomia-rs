import Foundation

actor DatabaseActor {
    func saveData() {
        print("Data saved")
    }
}

func start() {
    let actor = DatabaseActor()
    Task {
        await actor.saveData()
    }
}
