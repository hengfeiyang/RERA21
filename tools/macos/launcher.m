// Preserve Finder's Option shortcut and legacy preferences. All setup UI,
// storage and downloads run inside the same Rust client as on other desktops.
#import <AppKit/AppKit.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

int main(int argc, char **argv) {
    @autoreleasepool {
        NSString *engine = [NSBundle.mainBundle.executablePath.stringByDeletingLastPathComponent
                            stringByAppendingPathComponent:@"rera21-desktop"];
        setenv("RERA21_MAC_LAUNCHER", "1", 1);
        if (!getenv("RERA21_CONFIG_DIR")) {
            NSString *old = [NSUserDefaults.standardUserDefaults stringForKey:@"AssetDirectory"];
            if (!old.length || ![NSFileManager.defaultManager fileExistsAtPath:old]) {
                old = [@"~/Library/Application Support/RERA21/Assets" stringByExpandingTildeInPath];
            }
            if (old.length) setenv("RERA21_LEGACY_ASSETS", old.fileSystemRepresentation, 1);
        }
        char **args = calloc((size_t)argc + 2, sizeof(char *));
        if (!args) return 1;
        int n = 0;
        args[n++] = (char *)engine.fileSystemRepresentation;
        for (int i = 1; i < argc; i++) {
            if (strncmp(argv[i], "-psn_", 5) != 0) args[n++] = argv[i];
        }
        if (n == 1 && (NSEvent.modifierFlags & NSEventModifierFlagOption)) {
            args[n++] = "--manage-assets";
        }
        execv(args[0], args);
        perror("Unable to start rera21-desktop");
        free(args);
        return 1;
    }
}
