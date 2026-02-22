#import <Foundation/Foundation.h>

@interface Calculator : NSObject
- (int)add:(int)a and:(int)b;
@end

@implementation Calculator
- (int)add:(int)a and:(int)b {
    return a + b;
}
@end

int main() {
    Calculator *calc = [[Calculator alloc] init];
    [calc add:1 and:2];
    return 0;
}
