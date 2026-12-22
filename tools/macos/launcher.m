#import <AppKit/AppKit.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>
#import "AssetDownload.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static NSString *text(NSString *zh, NSString *en) {
    return [NSLocale.preferredLanguages.firstObject hasPrefix:@"zh"] ? zh : en;
}

static NSAlert *dialog(NSString *title, NSString *detail) {
    NSAlert *alert = [NSAlert new];
    alert.messageText = title;
    alert.informativeText = detail;
    return alert;
}

static void showError(NSString *detail) {
    NSAlert *alert = dialog(text(@"无法载入游戏资源", @"Unable to load game data"), detail);
    alert.alertStyle = NSAlertStyleWarning;
    [alert addButtonWithTitle:text(@"返回", @"Back")];
    [alert runModal];
}

// Poll in AppKit's modal mode. Cancelling one job cannot dismiss a later dialog.
static BOOL waitFor(NSString *title, BOOL (^finished)(NSProgressIndicator *)) {
    NSAlert *alert = dialog(title, @"");
    [alert addButtonWithTitle:text(@"取消", @"Cancel")].keyEquivalent = @"\e";
    NSProgressIndicator *bar = [[NSProgressIndicator alloc] initWithFrame:NSMakeRect(0, 0, 300, 18)];
    bar.indeterminate = YES;
    [bar startAnimation:nil];
    alert.accessoryView = bar;
    NSTimer *timer = [NSTimer timerWithTimeInterval:0.1 repeats:YES block:^(NSTimer *t) {
        if (finished(bar)) {
            [t invalidate];
            [NSApp stopModalWithCode:NSModalResponseOK];
        }
    }];
    [NSRunLoop.mainRunLoop addTimer:timer forMode:NSModalPanelRunLoopMode];
    NSModalResponse result = [alert runModal];
    [timer invalidate];
    [alert.window orderOut:nil];
    return result == NSModalResponseOK;
}

static NSTask *assetTool(NSArray<NSString *> *arguments) {
    NSTask *task = [NSTask new];
    task.executableURL = [NSBundle.mainBundle URLForAuxiliaryExecutable:@"rera21-asset-tool"];
    task.arguments = arguments;
    if (!task.executableURL || ![task launchAndReturnError:NULL]) return nil;
    return task;
}

static BOOL ready(NSString *dir) {
    BOOL isDir = NO;
    if (!dir.length || ![NSFileManager.defaultManager fileExistsAtPath:dir isDirectory:&isDir] || !isDir)
        return NO;
    NSTask *check = assetTool(@[@"check", dir]);
    if (!check) return NO;
    [check waitUntilExit];
    return check.terminationStatus == 0;
}

static NSString *installZIP(NSURL *file) {
    NSString *packs = [@"~/Library/Application Support/RERA21/Packs" stringByExpandingTildeInPath];
    NSError *error = nil;
    if (![NSFileManager.defaultManager createDirectoryAtPath:packs withIntermediateDirectories:YES
                                                 attributes:nil error:&error]) {
        showError(error.localizedDescription);
        return nil;
    }
    NSString *dest = [packs stringByAppendingPathComponent:NSUUID.UUID.UUIDString];
    NSTask *task = assetTool(@[@"install", file.path, dest]);
    if (!task) {
        showError(text(@"无法启动资源检查工具。", @"The data checker could not start."));
        return nil;
    }
    if (task.running && !waitFor(text(@"正在解压并检查资源…", @"Unpacking and checking game data…"),
                                 ^BOOL(NSProgressIndicator *unused) { (void)unused; return !task.running; })) {
        if (task.running) [task terminate];
        [task waitUntilExit];
        [NSFileManager.defaultManager removeItemAtPath:dest error:NULL];
        return nil;
    }
    if (task.terminationStatus != 0) {
        showError(text(@"请检查磁盘空间，并确认 ZIP 的同一目录内有完整的 ra2.mix、language.mix 和 multi.mix。",
                       @"Check available disk space. The ZIP must contain valid ra2.mix, language.mix and multi.mix in one folder."));
        return nil;
    }
    return dest;
}

static NSString *chooseLocal(void) {
    NSOpenPanel *picker = NSOpenPanel.openPanel;
    picker.canChooseFiles = YES;
    picker.canChooseDirectories = YES;
    picker.canCreateDirectories = NO;
    picker.allowsMultipleSelection = NO;
    picker.allowedContentTypes = @[UTTypeFolder, UTTypeZIP, [UTType typeWithFilenameExtension:@"mix"]];
    picker.title = text(@"选择本地游戏资源", @"Choose local game data");
    picker.prompt = text(@"载入", @"Load");
    picker.message = text(@"选择资源目录、其中任一 MIX 文件或 ZIP 包。三个 MIX 文件需要放在同一目录。",
                          @"Select a folder, a MIX file inside it, or a ZIP. Keep the three MIX files together.");
    if ([picker runModal] != NSModalResponseOK) return nil;
    NSURL *item = picker.URL;
    NSNumber *directory = nil;
    [item getResourceValue:&directory forKey:NSURLIsDirectoryKey error:NULL];
    if (!directory.boolValue && [item.pathExtension.lowercaseString isEqualToString:@"zip"]) {
        return installZIP(item);
    }
    NSString *dir = directory.boolValue ? item.path : item.URLByDeletingLastPathComponent.path;
    if (ready(dir)) return dir;
    showError(text(@"该目录缺少可读取的 ra2.mix、language.mix 或 multi.mix，或文件已损坏。",
                   @"The folder must contain readable, valid ra2.mix, language.mix and multi.mix files."));
    return nil;
}

// The launcher has no main nib. Supply editing shortcuts for the URL field.
static void installEditMenu(void) {
    NSMenu *menu = [NSMenu new];
    [menu addItemWithTitle:@"RERA21" action:NULL keyEquivalent:@""].submenu = [NSMenu new];
    NSString *title = text(@"编辑", @"Edit");
    NSMenu *edit = [[NSMenu alloc] initWithTitle:title];
    [edit addItemWithTitle:text(@"剪切", @"Cut") action:@selector(cut:) keyEquivalent:@"x"];
    [edit addItemWithTitle:text(@"复制", @"Copy") action:@selector(copy:) keyEquivalent:@"c"];
    [edit addItemWithTitle:text(@"粘贴", @"Paste") action:@selector(paste:) keyEquivalent:@"v"];
    [edit addItemWithTitle:text(@"全选", @"Select All") action:@selector(selectAll:) keyEquivalent:@"a"];
    [menu addItemWithTitle:title action:NULL keyEquivalent:@""].submenu = edit;
    NSApp.mainMenu = menu;
}

static NSString *chooseOnline(void) {
    NSTextField *input = [[NSTextField alloc] initWithFrame:NSMakeRect(0, 0, 352, 26)];
    input.placeholderString = @"https://…/assets.zip";
    input.usesSingleLineMode = YES;
    input.lineBreakMode = NSLineBreakByTruncatingMiddle;
    for (;;) {
        NSAlert *ask = dialog(text(@"从网上下载资源包", @"Download game data"),
            text(@"粘贴你有权使用的 ZIP 直链（HTTPS，最大 1 GiB）。地址不会保存。打开 RA2WEB 会在浏览器中访问游戏首页。",
                 @"Enter a trusted HTTPS link to a ZIP you have permission to use (up to 1 GiB). The URL is not saved. RA2WEB opens in your browser."));
        ask.accessoryView = input;
        ask.window.initialFirstResponder = input;
        [ask addButtonWithTitle:text(@"下载", @"Download")];
        [ask addButtonWithTitle:text(@"打开 RA2WEB", @"Open RA2WEB")];
        [ask addButtonWithTitle:text(@"返回", @"Back")].keyEquivalent = @"\e";
        NSModalResponse action = [ask runModal];
        if (action == NSAlertSecondButtonReturn) {
            [NSWorkspace.sharedWorkspace openURL:[NSURL URLWithString:@"https://game.ra2web.com/"]];
            continue;
        }
        if (action != NSAlertFirstButtonReturn) return nil;
        NSString *raw = [input.stringValue stringByTrimmingCharactersInSet:
                         NSCharacterSet.whitespaceAndNewlineCharacterSet];
        NSURL *url = [NSURL URLWithString:raw];
        if (![AssetDownload allowsURL:url]) {
            showError(text(@"请输入 HTTPS 地址，不要在地址中包含用户名或密码。",
                           @"Enter an HTTPS URL without a username or password."));
            continue;
        }
        // Keep the temporary ZIP alive until the helper has finished reading it.
        __attribute__((objc_precise_lifetime)) AssetDownload *download = [[AssetDownload alloc] initWithURL:url
            configuration:NSURLSessionConfiguration.ephemeralSessionConfiguration];
        BOOL done = waitFor(text(@"正在下载资源包…", @"Downloading game data…"),
                            ^BOOL(NSProgressIndicator *bar) {
            int64_t size = download.task.countOfBytesExpectedToReceive;
            if (size > 0) {
                bar.indeterminate = NO;
                bar.maxValue = (double)size;
                bar.doubleValue = (double)download.task.countOfBytesReceived;
            }
            return download.finished;
        });
        if (!done) {
            [download.task cancel];
            return nil;
        }
        if (download.error || !download.file) {
            showError(download.error.code == NSURLErrorDataLengthExceedsMaximum
                ? text(@"资源包超过 1 GiB。", @"The archive exceeds 1 GiB.")
                : text(@"下载失败。请检查网络和 ZIP 直链，或者返回选择本地资源。",
                       @"Download failed. Check your connection and ZIP link, or choose local data."));
            continue;
        }
        return installZIP(download.file);
    }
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
    installEditMenu();
    for (;;) {
        @autoreleasepool {
            NSAlert *choice = dialog(text(@"选择《红色警戒 2》游戏资源", @"Set up Red Alert 2"),
                text(@"需要 ra2.mix、language.mix 和 multi.mix。你可以选择已有资源，或通过链接下载 ZIP 包。按住 ⌥ 启动可重新选择。",
                     @"Choose existing game data or download a ZIP with ra2.mix, language.mix and multi.mix. Hold Option at launch to change your selection."));
            [choice addButtonWithTitle:text(@"选择本地目录或文件…", @"Choose Folder or File…")];
            [choice addButtonWithTitle:text(@"从网上下载…", @"Download from URL…")];
            [choice addButtonWithTitle:text(@"退出", @"Quit")].keyEquivalent = @"\e";
            NSModalResponse action = [choice runModal];
            NSString *dir;
            if (action == NSAlertFirstButtonReturn) dir = chooseLocal();
            else if (action == NSAlertSecondButtonReturn) dir = chooseOnline();
            else return nil;
            if (!dir) continue;
            [defaults setObject:dir forKey:@"AssetDirectory"];
            // execv replaces this process immediately after the panel closes.
            [defaults synchronize];
            return dir;
        }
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
            BOOL finder = argc == 1 || (argc == 2 && strncmp(argv[1], "-psn_", 5) == 0);
            BOOL choose = !offscreen && finder && (NSEvent.modifierFlags & NSEventModifierFlagOption);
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
