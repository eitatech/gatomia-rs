#include <iostream>

class Logger {
public:
    void log(const char* msg) {
        std::cout << msg << std::endl;
    }
};

int main() {
    Logger logger;
    logger.log("Hello C++");
    return 0;
}
