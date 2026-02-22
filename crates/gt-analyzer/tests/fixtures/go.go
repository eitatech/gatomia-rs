package main

import "fmt"

type Server struct {
    Port int
}

func (s *Server) Start() {
    fmt.Printf("Server starting on %d\n", s.Port)
}

func main() {
    server := &Server{Port: 8080}
    server.Start()
}
