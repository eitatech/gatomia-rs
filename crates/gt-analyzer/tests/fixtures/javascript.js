class HttpClient {
    constructor(baseUrl) {
        this.baseUrl = baseUrl;
    }

    async get(path) {
        const response = await fetch(`${this.baseUrl}${path}`);
        return response.json();
    }
}

function init() {
    const client = new HttpClient("https://api.example.com");
    client.get("/users");
}

init();
