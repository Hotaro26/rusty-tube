#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>
#include <stdint.h>
#include <stdio.h>

@interface RustyTubeLoginDelegate
    : NSObject <NSApplicationDelegate, NSWindowDelegate, WKNavigationDelegate, WKUIDelegate>
@property (nonatomic, strong) NSWindow *window;
@property (nonatomic, strong) WKWebView *webView;
@property (nonatomic, assign) BOOL fresh;
@property (nonatomic, assign) BOOL extractedDone;
@end

@implementation RustyTubeLoginDelegate

- (void)setupMenus:(NSApplication *)app {
    NSMenu *menubar = [[NSMenu alloc] init];

    NSMenuItem *appMenuItem = [[NSMenuItem alloc] init];
    [menubar addItem:appMenuItem];
    NSMenu *appMenu = [[NSMenu alloc] init];
    [appMenu addItemWithTitle:@"Close Window" action:@selector(performClose:) keyEquivalent:@"w"];
    [appMenu addItem:[NSMenuItem separatorItem]];
    [appMenu addItemWithTitle:@"Quit Sign In" action:@selector(terminate:) keyEquivalent:@"q"];
    [appMenuItem setSubmenu:appMenu];

    NSMenuItem *editMenuItem = [[NSMenuItem alloc] init];
    [menubar addItem:editMenuItem];
    NSMenu *editMenu = [[NSMenu alloc] initWithTitle:@"Edit"];
    [editMenu addItemWithTitle:@"Undo" action:@selector(undo:) keyEquivalent:@"z"];
    [editMenu addItemWithTitle:@"Redo" action:@selector(redo:) keyEquivalent:@"Z"];
    [editMenu addItem:[NSMenuItem separatorItem]];
    [editMenu addItemWithTitle:@"Cut" action:@selector(cut:) keyEquivalent:@"x"];
    [editMenu addItemWithTitle:@"Copy" action:@selector(copy:) keyEquivalent:@"c"];
    [editMenu addItemWithTitle:@"Paste" action:@selector(paste:) keyEquivalent:@"v"];
    [editMenu addItemWithTitle:@"Select All" action:@selector(selectAll:) keyEquivalent:@"a"];
    [editMenuItem setSubmenu:editMenu];

    [app setMainMenu:menubar];
}

- (void)applicationDidFinishLaunching:(NSNotification *)notification {
    (void)notification;
    NSApplication *app = [NSApplication sharedApplication];
    [self setupMenus:app];

    NSRect frame = NSMakeRect(0, 0, 520, 720);
    NSWindowStyleMask style = NSWindowStyleMaskTitled | NSWindowStyleMaskClosable |
                              NSWindowStyleMaskMiniaturizable | NSWindowStyleMaskResizable;
    self.window = [[NSWindow alloc] initWithContentRect:frame
                                              styleMask:style
                                                backing:NSBackingStoreBuffered
                                                  defer:NO];
    self.window.title = @"Sign in to YouTube";
    self.window.delegate = self;
    [self.window center];

    NSView *content = self.window.contentView;
    NSRect bounds = content.bounds;
    CGFloat barHeight = 44.0;

    NSView *topBar = [[NSView alloc]
        initWithFrame:NSMakeRect(0, bounds.size.height - barHeight, bounds.size.width, barHeight)];
    topBar.autoresizingMask = NSViewWidthSizable | NSViewMinYMargin;

    NSTextField *hintLabel = [NSTextField labelWithString:@"Sign in with Google, then wait a moment"];
    hintLabel.frame = NSMakeRect(14, 12, 290, 20);
    hintLabel.font = [NSFont systemFontOfSize:12.0];
    hintLabel.textColor = [NSColor secondaryLabelColor];
    hintLabel.autoresizingMask = NSViewMaxXMargin;
    [topBar addSubview:hintLabel];

    NSButton *useSessionBtn = [NSButton buttonWithTitle:@"Use Current Session"
                                                 target:self
                                                 action:@selector(onUseCurrentSession:)];
    useSessionBtn.frame = NSMakeRect(bounds.size.width - 172, 7, 158, 30);
    useSessionBtn.autoresizingMask = NSViewMinXMargin;
    [topBar addSubview:useSessionBtn];

    WKWebViewConfiguration *config = [[WKWebViewConfiguration alloc] init];
    config.websiteDataStore = self.fresh
        ? [WKWebsiteDataStore nonPersistentDataStore]
        : [WKWebsiteDataStore defaultDataStore];
    config.applicationNameForUserAgent = @"Version/18.0 Safari/605.1.15";

    NSRect webRect = NSMakeRect(0, 0, bounds.size.width, bounds.size.height - barHeight);
    self.webView = [[WKWebView alloc] initWithFrame:webRect configuration:config];
    self.webView.navigationDelegate = self;
    self.webView.UIDelegate = self;
    self.webView.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;

    [content addSubview:topBar];
    [content addSubview:self.webView];

    NSURL *loginURL = [NSURL URLWithString:
        @"https://accounts.google.com/ServiceLogin?service=youtube&continue=https://www.youtube.com/"];
    [self.webView loadRequest:[NSURLRequest requestWithURL:loginURL]];

    [self.window makeKeyAndOrderFront:nil];
    if (@available(macOS 14.0, *)) {
        [app activate];
    } else {
        [app activateIgnoringOtherApps:YES];
    }
}

- (void)onUseCurrentSession:(id)sender {
    (void)sender;
    [self tryExtractForced:YES];
}

- (void)webView:(WKWebView *)webView didFinishNavigation:(WKNavigation *)navigation {
    (void)navigation;
    if (self.extractedDone) {
        return;
    }
    NSString *uri = webView.URL.absoluteString ?: @"";
    if ([uri containsString:@"youtube.com"] && ![uri containsString:@"accounts.google.com"]) {
        __weak typeof(self) weakSelf = self;
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(600 * NSEC_PER_MSEC)),
                       dispatch_get_main_queue(), ^{
            [weakSelf tryExtractForced:NO];
        });
    }
}

- (WKWebView *)webView:(WKWebView *)webView
    createWebViewWithConfiguration:(WKWebViewConfiguration *)configuration
               forNavigationAction:(WKNavigationAction *)navigationAction
                    windowFeatures:(WKWindowFeatures *)windowFeatures {
    (void)configuration;
    (void)windowFeatures;
    if (!navigationAction.targetFrame.isMainFrame && navigationAction.request != nil) {
        [webView loadRequest:navigationAction.request];
    }
    return nil;
}

- (void)tryExtractForced:(BOOL)force {
    if (self.extractedDone) {
        return;
    }
    NSSet<NSString *> *authNames = [NSSet setWithObjects:
        @"SAPISID", @"__Secure-3PAPISID", @"SID", @"__Secure-3PSID", nil];
    WKHTTPCookieStore *cookieStore = self.webView.configuration.websiteDataStore.httpCookieStore;
    __weak typeof(self) weakSelf = self;
    [cookieStore getAllCookies:^(NSArray<NSHTTPCookie *> *cookies) {
        dispatch_async(dispatch_get_main_queue(), ^{
            typeof(self) strongSelf = weakSelf;
            if (!strongSelf || strongSelf.extractedDone) {
                return;
            }
            NSMutableArray<NSString *> *pairs = [NSMutableArray array];
            BOOL hasAuth = NO;
            for (NSHTTPCookie *c in cookies) {
                NSString *dom = c.domain.lowercaseString ?: @"";
                if (!([dom isEqualToString:@"youtube.com"] || [dom hasSuffix:@".youtube.com"])) {
                    continue;
                }
                if ([authNames containsObject:c.name]) {
                    hasAuth = YES;
                }
                [pairs addObject:[NSString stringWithFormat:@"%@=%@", c.name, c.value]];
            }
            if ((!force && !hasAuth) || pairs.count == 0) {
                return;
            }
            strongSelf.extractedDone = YES;
            NSString *cookieHeader = [pairs componentsJoinedByString:@"; "];
            NSString *js = @"(function(){var img=document.querySelector('#avatar-btn img, yt-img-shadow#avatar img'); return img ? img.src : '';})()";
            [strongSelf.webView evaluateJavaScript:js completionHandler:^(id result, NSError * _Nullable error) {
                (void)error;
                dispatch_async(dispatch_get_main_queue(), ^{
                    if ([result isKindOfClass:[NSString class]]) {
                        NSString *avatarUrl = [(NSString *)result
                            stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
                        if (avatarUrl.length > 0) {
                            printf("AVATAR:%s\n", avatarUrl.UTF8String);
                        }
                    }
                    printf("COOKIES:%s\n", cookieHeader.UTF8String);
                    fflush(stdout);
                    [strongSelf.window close];
                    [strongSelf stopRunLoop];
                });
            }];
        });
    }];
}

- (void)stopRunLoop {
    NSApplication *app = [NSApplication sharedApplication];
    [app stop:nil];
    NSEvent *wakeEvent = [NSEvent otherEventWithType:NSEventTypeApplicationDefined
                                            location:NSZeroPoint
                                       modifierFlags:0
                                           timestamp:0
                                        windowNumber:0
                                             context:nil
                                             subtype:0
                                               data1:0
                                               data2:0];
    if (wakeEvent) {
        [app postEvent:wakeEvent atStart:YES];
    }
}

- (void)windowWillClose:(NSNotification *)notification {
    (void)notification;
    [self stopRunLoop];
}

- (BOOL)applicationShouldTerminateAfterLastWindowClosed:(NSApplication *)sender {
    (void)sender;
    return NO;
}

@end

int32_t rustytube_macos_login_webview(int32_t fresh) {
    @autoreleasepool {
        NSApplication *app = [NSApplication sharedApplication];
        [app setActivationPolicy:NSApplicationActivationPolicyRegular];
        __attribute__((objc_precise_lifetime)) RustyTubeLoginDelegate *delegate =
            [[RustyTubeLoginDelegate alloc] init];
        delegate.fresh = (fresh != 0);
        app.delegate = delegate;
        [app run];
        return 0;
    }
}
