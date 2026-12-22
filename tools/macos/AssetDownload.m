#import "AssetDownload.h"

static const int64_t maxBytes = 1LL << 30;

@interface AssetDownload ()
@property (atomic, readwrite) BOOL finished;
@end

@implementation AssetDownload

+ (BOOL)allowsURL:(NSURL *)url {
    return [url.scheme.lowercaseString isEqualToString:@"https"] &&
           url.host.length && !url.user && !url.password;
}

- (instancetype)initWithURL:(NSURL *)url configuration:(NSURLSessionConfiguration *)config {
    if (![AssetDownload allowsURL:url]) return nil;
    if ((self = [super init])) {
        config.HTTPCookieStorage = nil;
        config.URLCredentialStorage = nil;
        config.URLCache = nil;
        config.timeoutIntervalForRequest = 30;
        config.timeoutIntervalForResource = 1800;
        NSURLSession *session = [NSURLSession sessionWithConfiguration:config
                                                              delegate:self delegateQueue:nil];
        _task = [session downloadTaskWithURL:url];
        [_task resume];
        [session finishTasksAndInvalidate];
    }
    return self;
}

- (void)URLSession:(NSURLSession *)session task:(NSURLSessionTask *)task
        willPerformHTTPRedirection:(NSHTTPURLResponse *)response
        newRequest:(NSURLRequest *)request
        completionHandler:(void (^)(NSURLRequest *))completionHandler {
    completionHandler([AssetDownload allowsURL:request.URL] ? request : nil);
}

- (void)URLSession:(NSURLSession *)session downloadTask:(NSURLSessionDownloadTask *)task
       didWriteData:(int64_t)bytes totalBytesWritten:(int64_t)total
       totalBytesExpectedToWrite:(int64_t)expected {
    if (total > maxBytes || expected > maxBytes) {
        _error = [NSError errorWithDomain:NSURLErrorDomain
                                     code:NSURLErrorDataLengthExceedsMaximum userInfo:nil];
        [task cancel];
    }
}

- (void)URLSession:(NSURLSession *)session downloadTask:(NSURLSessionDownloadTask *)task
        didFinishDownloadingToURL:(NSURL *)location {
    NSHTTPURLResponse *response = (NSHTTPURLResponse *)task.response;
    if (_error) return;
    if (![response isKindOfClass:NSHTTPURLResponse.class] || response.statusCode != 200 ||
        ![AssetDownload allowsURL:response.URL]) {
        _error = [NSError errorWithDomain:NSURLErrorDomain code:NSURLErrorBadServerResponse userInfo:nil];
        return;
    }
    NSNumber *size = nil;
    NSError *error = nil;
    if (![location getResourceValue:&size forKey:NSURLFileSizeKey error:&error]) {
        _error = error;
        return;
    }
    if (size.longLongValue > maxBytes) {
        _error = [NSError errorWithDomain:NSURLErrorDomain
                                     code:NSURLErrorDataLengthExceedsMaximum userInfo:nil];
        return;
    }
    NSURL *dest = [[NSURL fileURLWithPath:NSTemporaryDirectory() isDirectory:YES]
                   URLByAppendingPathComponent:NSUUID.UUID.UUIDString];
    if ([NSFileManager.defaultManager moveItemAtURL:location toURL:dest error:&error]) {
        _file = dest;
    } else {
        _error = error;
    }
}

- (void)URLSession:(NSURLSession *)session task:(NSURLSessionTask *)task
        didCompleteWithError:(NSError *)error {
    if (!_error) _error = error;
    // Publish the result to the modal UI only after all delegate work is complete.
    self.finished = YES;
}

- (void)dealloc {
    if (_file) [NSFileManager.defaultManager removeItemAtURL:_file error:NULL];
}
@end
