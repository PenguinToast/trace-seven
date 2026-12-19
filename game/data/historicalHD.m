#import <CoreImage/CoreImage.h>
#import <VideoToolbox/VTFrameProcessor.h>
#import <VideoToolbox/VTFrameProcessor_LowLatencySuperResolutionScaler.h>
#import <webp/encode.h>

static CVPixelBufferRef buffer(NSDictionary *attributes) {
    CVPixelBufferRef result;
    CVReturn status =
        CVPixelBufferCreate(NULL, [attributes[(__bridge id)kCVPixelBufferWidthKey] intValue],
                            [attributes[(__bridge id)kCVPixelBufferHeightKey] intValue],
                            [attributes[(__bridge id)kCVPixelBufferPixelFormatTypeKey] intValue],
                            (__bridge CFDictionaryRef)attributes, &result);
    if (status != kCVReturnSuccess) {
        NSLog(@"Pixel buffer: %d", status);
        exit(1);
    }
    // Match the JPEG color matrix on both sides of VideoToolbox's 420v buffers.
    CVBufferSetAttachment(result, kCVImageBufferYCbCrMatrixKey, kCVImageBufferYCbCrMatrix_ITU_R_601_4,
                          kCVAttachmentMode_ShouldPropagate);
    return result;
}

int main(int argc, const char *argv[]) {
    @autoreleasepool {
        if (argc < 3 || argc % 2 == 0) {
            NSLog(@"Expected source and destination path pairs");
            return 1;
        }
        // Pad the 300 x (418..431) scans by extending their edge pixels to a
        // common multiple of 16. Reuse a single session for all scan sizes.
        const int w = 304, h = 432, scale = 4;
        if (![[VTLowLatencySuperResolutionScalerConfiguration supportedScaleFactorsForFrameWidth:w
                                                                                     frameHeight:h]
                containsObject:@(scale)]) {
            NSLog(@"Local 4x ML super resolution unavailable");
            return 1;
        }
        VTLowLatencySuperResolutionScalerConfiguration *cfg =
            [[VTLowLatencySuperResolutionScalerConfiguration alloc] initWithFrameWidth:w
                                                                           frameHeight:h
                                                                           scaleFactor:scale];
        VTFrameProcessor *processor = [VTFrameProcessor new];
        NSError *err = nil;
        if (![processor startSessionWithConfiguration:cfg error:&err]) {
            NSLog(@"Start: %@", err);
            return 1;
        }
        CVPixelBufferRef src = buffer(cfg.sourcePixelBufferAttributes),
                         dst = buffer(cfg.destinationPixelBufferAttributes);
        CIContext *context = [CIContext contextWithOptions:@{
            kCIContextWorkingColorSpace : NSNull.null,
            kCIContextCacheIntermediates : @NO
        }];
        const int width = 750, height = 1050;
        uint8_t *pixels = malloc(width * height * 4);
        if (!pixels) return 1;
        for (int i = 1; i + 1 < argc; i += 2)
            @autoreleasepool {
                CIImage *image = [CIImage imageWithContentsOfURL:[NSURL fileURLWithPath:@(argv[i])]];
                if (!image || image.extent.size.width != 300 || image.extent.size.height > h) {
                    NSLog(@"Invalid scan: %s", argv[i]);
                    return 1;
                }
                [context render:image.imageByClampingToExtent
                    toCVPixelBuffer:src
                             bounds:CGRectMake(0, 0, w, h)
                         colorSpace:NULL];
                CMTime time = CMTimeMake(i, 1);
                VTFrameProcessorFrame *source = [[VTFrameProcessorFrame alloc] initWithBuffer:src
                                                                        presentationTimeStamp:time];
                VTFrameProcessorFrame *dest = [[VTFrameProcessorFrame alloc] initWithBuffer:dst
                                                                      presentationTimeStamp:time];
                VTLowLatencySuperResolutionScalerParameters *params =
                    [[VTLowLatencySuperResolutionScalerParameters alloc] initWithSourceFrame:source
                                                                            destinationFrame:dest];
                if (![processor processWithParameters:params error:&err]) {
                    NSLog(@"Scale: %@", err);
                    return 1;
                }
                // Scale the original scan extent only, including its entire frame.
                // This drops the padding and matches registration in the SVG.
                float sx = width / (image.extent.size.width * scale),
                      sy = height / (image.extent.size.height * scale);
                CIImage *large = [CIImage imageWithCVPixelBuffer:dst];
                CIImage *final =
                    [large.imageByClampingToExtent imageByApplyingFilter:@"CILanczosScaleTransform"
                                                     withInputParameters:@{
                                                         kCIInputScaleKey : @(sy),
                                                         kCIInputAspectRatioKey : @(sx / sy)
                                                     }];
                final = [final imageByApplyingFilter:@"CIUnsharpMask"
                                 withInputParameters:@{
                                     kCIInputRadiusKey : @0.8,
                                     kCIInputIntensityKey : @0.32
                                 }];
                [context render:final
                       toBitmap:pixels
                       rowBytes:4 * width
                         bounds:CGRectMake(0, 0, width, height)
                         format:kCIFormatRGBA8
                     colorSpace:NULL];
                uint8_t *encoded;
                size_t length = WebPEncodeRGBA(pixels, width, height, 4 * width, 88, &encoded);
                if (!length || ![[NSData dataWithBytes:encoded length:length] writeToFile:@(argv[i + 1])
                                                                               atomically:YES]) {
                    NSLog(@"Failed to write %s", argv[i + 1]);
                    return 1;
                }
                WebPFree(encoded);
            }
        [processor endSession];
        CVPixelBufferRelease(src);
        CVPixelBufferRelease(dst);
        free(pixels);
    }
}
