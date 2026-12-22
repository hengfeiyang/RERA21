#import <AppKit/AppKit.h>
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

// Resolve local game data without changing the signed bundle or the game files.
static BOOL ready(NSString *dir) {
    if (!dir.length) return NO;
    NSFileManager *fm = NSFileManager.defaultManager;
    NSArray<NSString *> *names = [fm contentsOfDirectoryAtPath:dir error:NULL];
    for (NSString *required in @[@"language.mix", @"multi.mix", @"ra2.mix"]) {
        BOOL found = NO;
        for (NSString *name in names) {
            if ([name caseInsensitiveCompare:required] != NSOrderedSame) continue;
            NSString *file = [dir stringByAppendingPathComponent:name];
            BOOL isDir = NO;
            if ([fm fileExistsAtPath:file isDirectory:&isDir] && !isDir &&
                [fm isReadableFileAtPath:file] &&
                [fm attributesOfItemAtPath:file error:NULL].fileSize > 0) {
                found = YES;
                break;
            }
        }
        if (!found) return NO;
    }
    return YES;
}

static NSString *assets(NSBundle *bundle, BOOL choose, BOOL offscreen) {
    NSUserDefaults *defaults = NSUserDefaults.standardUserDefaults;
    if (!choose) {
        NSString *env = NSProcessInfo.processInfo.environment[@"RERA21_ASSETS"];
        if (ready(env)) return env;
        NSString *saved = [defaults stringForKey:@"AssetDirectory"];
        if (ready(saved)) return saved;
        NSString *support = [@"~/Library/Application Support/RERA21/Assets" stringByExpandingTildeInPath];
        if (ready(support)) return support;
        NSString *beside = [bundle.bundlePath.stringByDeletingLastPathComponent
                             stringByAppendingPathComponent:@"assets"];
        if (ready(beside)) return beside;
    }

    if (offscreen) return nil;
    [NSApplication sharedApplication];
    [NSApp activateIgnoringOtherApps:YES];
    BOOL chinese = [NSLocale.preferredLanguages.firstObject hasPrefix:@"zh"];
    NSOpenPanel *picker = NSOpenPanel.openPanel;
    picker.canChooseFiles = NO;
    picker.canChooseDirectories = YES;
    picker.canCreateDirectories = NO;
    picker.allowsMultipleSelection = NO;
    picker.title = chinese ? @"选择游戏资源目录" : @"Choose game data";
    picker.prompt = chinese ? @"载入" : @"Load";
    picker.message = chinese
        ? @"选择你有权使用的红警 2 游戏目录。需要 ra2.mix、language.mix 和 multi.mix。应用只会记住目录位置。"
        : @"Select your Red Alert 2 directory with ra2.mix, language.mix and multi.mix. Only its location will be saved.";
    for (;;) {
        if ([picker runModal] != NSModalResponseOK) return nil;
        NSString *dir = picker.URL.path;
        if (ready(dir)) {
            [defaults setObject:dir forKey:@"AssetDirectory"];
            // execv replaces this process immediately after the panel closes.
            [defaults synchronize];
            return dir;
        }
        picker.message = chinese
            ? @"此目录缺少可读取的 ra2.mix、language.mix 或 multi.mix。请选择包含这三个文件的目录。"
            : @"Missing or unreadable files. Choose the folder containing ra2.mix, language.mix and multi.mix.";
    }
}

int main(int argc, char **argv) {
    @autoreleasepool {
        NSBundle *bundle = NSBundle.mainBundle;
        BOOL explicitRoot = NO, offscreen = NO;
        for (int i = 1; i < argc; ++i) {
            if (strcmp(argv[i], "--assets") == 0) explicitRoot = YES;
            if (strcmp(argv[i], "--offscreen") == 0) offscreen = YES;
        }
        NSString *dir = nil;
        if (!explicitRoot) {
            BOOL choose = argc == 1 && (NSEvent.modifierFlags & NSEventModifierFlagOption) != 0;
            dir = assets(bundle, choose, offscreen);
            if (!dir) {
                if (!offscreen) return 0;
                fprintf(stderr, "No game data. Pass --assets DIR or set RERA21_ASSETS.\n");
                return 2;
            }
        }
        NSString *engine = [bundle.executablePath.stringByDeletingLastPathComponent
                             stringByAppendingPathComponent:@"rera21-desktop"];
        char **args = calloc((size_t)argc + 8, sizeof(char *));
        if (!args) return 1;
        int n = 0;
        args[n++] = (char *)engine.fileSystemRepresentation;
        if (dir) {
            args[n++] = "--assets";
            args[n++] = (char *)dir.fileSystemRepresentation;
        }
        args[n++] = "--profile";
        args[n++] = "ra2";
        args[n++] = "--speed";
        args[n++] = "4";
        for (int i = 1; i < argc; ++i) {
            if (strncmp(argv[i], "-psn_", 5) != 0) args[n++] = argv[i];
        }
        execv(args[0], args);
        perror("Unable to start rera21-desktop");
        free(args);
        return 1;
    }
}
