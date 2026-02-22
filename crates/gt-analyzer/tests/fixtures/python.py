class UserManager:
    def __init__(self, name):
        self.name = name

    def get_name(self):
        return self.name


def main():
    user = UserManager("Alice")
    print(user.get_name())


if __name__ == "__main__":
    main()
