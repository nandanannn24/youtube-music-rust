#import <Foundation/Foundation.h>

extern void aeri_ios_prepare_runtime(void);
extern void ytm_ios_main(void);

// winit owns UIApplicationMain on iOS, so we do NOT use @main / @UIApplicationMain.
// Prepare AVAudioSession and observers first, then hand execution to Rust's eframe + winit.
int main(int argc, char *argv[]) {
    (void)argc;
    (void)argv;
    @autoreleasepool {
        aeri_ios_prepare_runtime();
        ytm_ios_main();
    }
    return 0;
}
