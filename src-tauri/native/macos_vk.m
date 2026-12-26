// the layer behind the page that mpv draws into with vulkan. mpv only gets a surface of it,
// see mpv/embed_vk.h of magnolia-org/mpv

#import <AppKit/AppKit.h>
#import <QuartzCore/QuartzCore.h>
#include <stdbool.h>
#include <stdint.h>

// what is needed of vulkan and libmpv, so that neither's headers are
typedef void (*PFN_vkVoidFunction)(void);
typedef PFN_vkVoidFunction (*PFN_vkGetInstanceProcAddr)(void *instance, const char *name);
typedef struct VkMetalSurfaceCreateInfoEXT {
    int sType;
    const void *pNext;
    uint32_t flags;
    const void *pLayer;
} VkMetalSurfaceCreateInfoEXT;
typedef int (*PFN_vkCreateMetalSurfaceEXT)(void *instance, const VkMetalSurfaceCreateInfoEXT *info,
                                           const void *allocator, uint64_t *surface);
#define VK_STRUCTURE_TYPE_METAL_SURFACE_CREATE_INFO_EXT 1000217000

void mpv_vk_embed_resize(int width, int height);

// moltenvk sets the drawable size to 1x1 to force a presentation to complete, which can leave
// it stuck there and flicker (same workaround as mpv's MetalLayer)
@interface MagnoliaMetalLayer : CAMetalLayer
@end

@implementation MagnoliaMetalLayer
- (void)setDrawableSize:(CGSize)size
{
    if (size.width > 1 && size.height > 1)
        [super setDrawableSize:size];
}
@end

static CAMetalLayer *g_layer;

bool magnolia_vk_create_surface(void *priv, void *instance, void *get_proc_addr, uint64_t *surface)
{
    (void)priv;
    PFN_vkCreateMetalSurfaceEXT create = (PFN_vkCreateMetalSurfaceEXT)(
        (PFN_vkGetInstanceProcAddr)get_proc_addr)(instance, "vkCreateMetalSurfaceEXT");
    VkMetalSurfaceCreateInfoEXT info = {
        .sType = VK_STRUCTURE_TYPE_METAL_SURFACE_CREATE_INFO_EXT,
        .pLayer = (__bridge const void *)g_layer,
    };
    return g_layer && create && create(instance, &info, NULL, surface) == 0;
}

// moltenvk switches the layer to hdr (colorspace + edr) from the video thread, which has no run
// loop, so the change only showed up once the main thread committed a transaction (e.g. on a
// resize). flush it as soon as it happens.
void magnolia_vk_presented(void *priv)
{
    (void)priv;
    static bool last_edr;
    static CGColorSpaceRef last_colorspace;
    bool edr = g_layer.wantsExtendedDynamicRangeContent;
    CGColorSpaceRef colorspace = g_layer.colorspace;
    if (edr != last_edr || colorspace != last_colorspace) {
        last_edr = edr;
        last_colorspace = colorspace;
        [CATransaction flush];
    }
}

void magnolia_vk_sync(void *view);

// create the video layer as the bottom sublayer of `view` (the window's content view).
// must run on the main thread.
void magnolia_vk_attach(void *view)
{
    NSView *v = (__bridge NSView *)view;
    v.wantsLayer = YES;
    CAMetalLayer *layer = [MagnoliaMetalLayer layer];
    layer.opaque = YES;
    layer.backgroundColor = NSColor.blackColor.CGColor;
    layer.framebufferOnly = YES;
    layer.autoresizingMask = kCALayerWidthSizable | kCALayerHeightSizable;
    layer.needsDisplayOnBoundsChange = NO;
    [v.layer insertSublayer:layer atIndex:0];
    g_layer = layer;
    magnolia_vk_sync(view);
}

// match the layer to the view's bounds and backing scale. must run on the main thread.
void magnolia_vk_sync(void *view)
{
    if (!g_layer)
        return;
    NSView *v = (__bridge NSView *)view;
    CGFloat scale = v.window ? v.window.backingScaleFactor : 2.0;
    [CATransaction begin];
    [CATransaction setDisableActions:YES];
    g_layer.frame = v.layer.bounds;
    g_layer.contentsScale = scale;
    [CATransaction commit];
    mpv_vk_embed_resize((int)(v.bounds.size.width * scale), (int)(v.bounds.size.height * scale));
}

void magnolia_vk_detach(void)
{
    [g_layer removeFromSuperlayer];
    g_layer = nil;
}
