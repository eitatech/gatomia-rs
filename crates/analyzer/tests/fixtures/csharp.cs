using System;

namespace TestApp {
    public class Processor {
        public void Process() {
            Console.WriteLine("Processing");
        }
    }

    class Program {
        static void Main() {
            var p = new Processor();
            p.Process();
        }
    }
}
