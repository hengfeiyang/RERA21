#import <Foundation/Foundation.h>

// One explicitly requested transfer. The temporary file belongs to this object.
@interface AssetDownload : NSObject <NSURLSessionDownloadDelegate>
@property (readonly, nonatomic) NSURLSessionDownloadTask *task;
@property (readonly, atomic) BOOL finished;
@property (readonly, nonatomic) NSURL *file;
@property (readonly, nonatomic) NSError *error;
+ (BOOL)allowsURL:(NSURL *)url;
- (instancetype)initWithURL:(NSURL *)url configuration:(NSURLSessionConfiguration *)config;
@end
