#import "../AssetDownload.h"
#include <assert.h>

// All requests are intercepted. Tests never contact a service or need game data.
static NSData *fixture;
@interface PackProtocol : NSURLProtocol
@end
@implementation PackProtocol
+ (BOOL)canInitWithRequest:(NSURLRequest *)request { return YES; }
+ (NSURLRequest *)canonicalRequestForRequest:(NSURLRequest *)request { return request; }
- (void)stopLoading {}
- (void)startLoading {
    NSURL *url = self.request.URL;
    if ([url.path isEqualToString:@"/wait"]) return;
    if ([url.path isEqualToString:@"/interrupt"]) {
        [self.client URLProtocol:self didFailWithError:
            [NSError errorWithDomain:NSURLErrorDomain code:NSURLErrorNetworkConnectionLost userInfo:nil]];
        return;
    }
    NSInteger status = [url.path isEqualToString:@"/missing"] ? 404 : 200;
    NSString *length = [url.path isEqualToString:@"/oversized"] ? @"1073741825" : @(fixture.length).stringValue;
    NSHTTPURLResponse *response = [[NSHTTPURLResponse alloc] initWithURL:url statusCode:status
        HTTPVersion:@"HTTP/1.1" headerFields:@{@"Content-Length":length}];
    [self.client URLProtocol:self didReceiveResponse:response cacheStoragePolicy:NSURLCacheStorageNotAllowed];
    [self.client URLProtocol:self didLoadData:fixture];
    if (![url.path isEqualToString:@"/oversized"]) [self.client URLProtocolDidFinishLoading:self];
}
@end

static AssetDownload *fetch(NSString *path) {
    NSURLSessionConfiguration *config = NSURLSessionConfiguration.ephemeralSessionConfiguration;
    config.protocolClasses = @[PackProtocol.class];
    NSURL *url = [NSURL URLWithString:[@"https://fixture.invalid" stringByAppendingString:path]];
    AssetDownload *job = [[AssetDownload alloc] initWithURL:url configuration:config];
    if ([path isEqualToString:@"/wait"]) [job.task cancel];
    for (int i = 0; i < 500 && !job.finished; i++) [NSThread sleepForTimeInterval:0.01];
    assert(job.finished);
    return job;
}

int main(int argc, char **argv) {
    @autoreleasepool {
        assert(argc == 3);
        fixture = [NSData dataWithContentsOfFile:@(argv[1])];
        assert(fixture.length);
        for (NSString *bad in @[@"file:///tmp/x", @"http://fixture.invalid/x", @"https://user@fixture.invalid/x", @"https://"]) {
            assert(![AssetDownload allowsURL:[NSURL URLWithString:bad]]);
        }
        AssetDownload *ok = fetch(@"/pack.zip");
        assert(!ok.error && ok.file);
        assert([fixture isEqualToData:[NSData dataWithContentsOfURL:ok.file]]);
        assert([NSFileManager.defaultManager copyItemAtPath:ok.file.path toPath:@(argv[2]) error:NULL]);
        for (NSString *path in @[@"/missing", @"/interrupt", @"/wait", @"/oversized"]) {
            AssetDownload *job = fetch(path);
            assert(job.error && !job.file);
            printf("Rejected %s (%ld)\n", path.UTF8String, (long)job.error.code);
        }
    }
    return 0;
}
