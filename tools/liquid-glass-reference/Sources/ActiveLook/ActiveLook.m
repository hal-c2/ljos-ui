// Sources: https://developer.apple.com/documentation/objectivec/objective-c_runtime
//   (class_replaceMethod); main.swift's SceneWindow and SceneApplication (the same
//   hooks, measured there).
// Loaded into another program with DYLD_INSERT_LIBRARIES: every window of that
// program then draws its active look without the program being activated, and
// with ACTIVE_LOOK_GLASS_TINT set (0 Clear .. 1 Tinted) the program sees that as
// the Liquid Glass slider, as Apple's app does with `-NSGlassTintAmount`.
//
// DECISION: Liquid Glass in a window that is not active is drawn flat, and
// activating the program would take the keyboard from whoever is working (and a
// background launch is never activated on macOS 14 and later). Apple's app says
// it is active through its own subclasses (main.swift); a program the kit did
// not write, such as `ljos run`, is told the same by replacing those methods on
// NSWindow and NSApplication themselves when this library loads. Only for
// taking pictures: nothing here belongs in an application.

#import <AppKit/AppKit.h>
#import <objc/runtime.h>

static BOOL alwaysYes(id self, SEL _cmd) {
    (void)self;
    (void)_cmd;
    return YES;
}

static void sayYes(Class cls, const char *name) {
    SEL sel = sel_registerName(name);
    Method method = class_getInstanceMethod(cls, sel);
    // A BOOL getter's encoding where the method is private and unknown here.
    const char *types = method ? method_getTypeEncoding(method) : "B@:";
    class_replaceMethod(cls, sel, (IMP)alwaysYes, types);
}

/// `-NSGlassTintAmount` for a program whose own arguments cannot carry it: the
/// argument domain is where AppKit reads such an argument from.
static void glassTint(void) {
    const char *tint = getenv("ACTIVE_LOOK_GLASS_TINT");
    if (tint == NULL || *tint == '\0') {
        return;
    }
    NSUserDefaults *defaults = [NSUserDefaults standardUserDefaults];
    NSMutableDictionary *args = [NSMutableDictionary dictionary];
    NSDictionary *given = [defaults volatileDomainForName:NSArgumentDomain];
    if (given != nil) {
        [args addEntriesFromDictionary:given];
    }
    args[@"NSGlassTintAmount"] = @(atof(tint));
    [defaults setVolatileDomain:args forName:NSArgumentDomain];
}

__attribute__((constructor)) static void activeLook(void) {
    glassTint();
    Class window = [NSWindow class];
    sayYes(window, "isKeyWindow");
    sayYes(window, "isMainWindow");
    sayYes(window, "_hasActiveAppearance");
    sayYes(window, "_hasActiveAppearanceIgnoringKeyFocus");
    sayYes(window, "_hasKeyAppearance");
    sayYes(window, "_hasMainAppearance");
    Class app = [NSApplication class];
    sayYes(app, "isActive");
    sayYes(app, "_isActiveApp");
}
