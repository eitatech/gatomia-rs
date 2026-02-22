interface User {
    id: number;
    name: string;
}

class AuthService {
    login(user: User): boolean {
        console.log(`User ${user.name} logged in`);
        return true;
    }
}

const service = new AuthService();
service.login({ id: 1, name: "Bob" });
