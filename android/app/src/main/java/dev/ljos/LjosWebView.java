package dev.ljos;

import android.app.Activity;
import android.content.Context;
import android.content.MutableContextWrapper;
import android.content.pm.ApplicationInfo;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.PixelFormat;
import android.graphics.PorterDuff;
import android.media.Image;
import android.media.ImageReader;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import android.os.SystemClock;
import android.util.Log;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.webkit.ConsoleMessage;
import android.webkit.JavascriptInterface;
import android.webkit.PermissionRequest;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;
import androidx.webkit.ScriptHandler;
import androidx.webkit.WebViewCompat;
import androidx.webkit.WebViewFeature;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.SecureRandom;
import java.util.Collections;
import java.util.HashMap;
import java.util.Map;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * The system's WebView, for the application's native side (ljos_webengine's
 * Android backend): each page is a WebView of the activity that is never
 * shown on screen. It draws each picture into an ImageReader on a thread of
 * its own, whose pixels the native side makes the view's image, so the
 * application draws the page as it draws any item: clipped, transformed and
 * stacked under what lies over it.
 *
 * <p>A view is named by the native side's handle. The native side's calls
 * ({@link #call}) come from its own thread and are posted to the main
 * thread, where a WebView is used; what a WebView says of its page it says
 * by that handle ({@link #nativeEvent}), and nothing after {@code
 * OP_CLOSE}.
 */
public final class LjosWebView {
    private static final String TAG = "LjosWebView";

    // What the native side asks; ljos_webengine's system/android.rs `op`.
    private static final int OP_NAVIGATE = 0;
    private static final int OP_BACK = 1;
    private static final int OP_FORWARD = 2;
    private static final int OP_RELOAD = 3;
    private static final int OP_STOP = 4;
    private static final int OP_RESIZE = 5;
    private static final int OP_ZOOM = 6;
    private static final int OP_HIDDEN = 7;
    private static final int OP_FOCUS = 8;
    private static final int OP_RUN = 9;
    private static final int OP_SCRIPTS = 10;
    private static final int OP_TOUCH = 11;
    private static final int OP_WHEEL = 12;
    private static final int OP_COMPOSE = 13;
    private static final int OP_COMMIT = 14;
    private static final int OP_REDRAW = 15;
    private static final int OP_CLOSE = 16;
    private static final int OP_AGENT = 17;
    private static final int OP_JAVASCRIPT = 18;
    private static final int OP_BACKGROUND = 19;

    // What a page says; system/android.rs `ev`.
    private static final int EV_PAGE_STARTED = 0;
    private static final int EV_PAGE_FINISHED = 1;
    private static final int EV_MAIN_ERROR = 2;
    private static final int EV_HTTP_ERROR = 3;
    private static final int EV_PROGRESS = 4;
    private static final int EV_TITLE = 5;
    private static final int EV_URL = 6;
    private static final int EV_HISTORY = 7;
    private static final int EV_CONSOLE = 8;
    private static final int EV_RENDERER_GONE = 9;
    private static final int EV_CLOSE = 10;
    private static final int EV_MESSAGE = 11;

    private static final Handler main = new Handler(Looper.getMainLooper());

    /** The views open, by handle; touched on the main thread only. */
    private static final Map<Long, Page> open = new HashMap<>();

    /**
     * What every view's WebView sits in: one layout of the activity on
     * screen, under the surface the application draws in and never seen.
     */
    private static Holder holder;

    private LjosWebView() {}

    private static native void nativeEvent(long handle, int kind, String a, String b, int x, int y);

    private static native void nativeScript(long handle, long id, String json);

    private static native void nativeFrame(
            long handle, int width, int height, ByteBuffer pixels, int rowStride);

    /**
     * Why no page can be shown, or null when one can: the system has no
     * WebView while its provider is being updated or where none is
     * installed.
     */
    public static String unavailable(Context context) {
        try {
            if (WebView.getCurrentWebViewPackage() == null) {
                return "this system has no WebView installed";
            }
            return null;
        } catch (RuntimeException e) {
            return "the system's WebView is not there: " + e;
        }
    }

    /** Empties the HTTP cache every WebView of the application shares. */
    public static void clearCache(Context context) {
        main.post(() -> {
            // The cache is the application's, whichever WebView clears it.
            if (!open.isEmpty()) {
                open.values().iterator().next().web.clearCache(false);
                return;
            }
            Activity activity = LjosActivity.current();
            if (activity != null) {
                WebView web = new WebView(activity);
                web.clearCache(false);
                web.destroy();
            }
        });
    }

    /**
     * Makes the view {@code handle} as the JSON {@code start} says (its
     * page, size, scale, zoom, background, user agent, scripts), and loads
     * its page.
     */
    public static void open(Context context, long handle, String start) {
        final JSONObject json;
        try {
            json = new JSONObject(start);
        } catch (JSONException e) {
            throw new IllegalArgumentException("a WebView's start is not JSON: " + e);
        }
        main.post(() -> {
            Activity activity = LjosActivity.current();
            if (activity == null) {
                Log.w(TAG, "no activity to make WebView " + handle + " in");
                return;
            }
            Page page = new Page(handle, json);
            open.put(handle, page);
            page.make(activity);
            String url = json.optString("url", "");
            if (!url.isEmpty()) {
                page.navigate(url);
            }
        });
    }

    /** Does {@code op} to the view {@code handle}; see the native side's `op`. */
    public static void call(long handle, int op, String text, double a, double b, double c) {
        main.post(() -> {
            Page page = open.get(handle);
            if (page == null) {
                return;
            }
            page.call(op, text, a, b, c);
        });
    }

    /**
     * The activity on screen is {@code activity} now (the first, or one
     * made again after a turn): every view moves to it. Called from its
     * onCreate.
     */
    static void attach(Activity activity) {
        main.post(() -> {
            if (holder != null && holder.activity == activity) {
                return;
            }
            Holder old = holder;
            holder = null;
            for (Page page : open.values()) {
                page.context.setBaseContext(activity);
                if (old != null) {
                    old.layout.removeView(page.web);
                }
                holder(activity).layout.addView(page.web, page.params());
            }
        });
    }

    /** The holder in {@code activity}, made the first time it is asked. */
    private static Holder holder(Activity activity) {
        if (holder == null || holder.activity != activity) {
            holder = new Holder(activity);
        }
        return holder;
    }

    /**
     * The layout the WebViews sit in. It takes no touch and no screen
     * reader sees it: what a user touches or reads is the application's
     * surface, which hands the view what is for it.
     */
    private static final class Holder {
        final Activity activity;
        final FrameLayout layout;

        Holder(Activity activity) {
            this.activity = activity;
            layout = new FrameLayout(activity) {
                @Override
                public boolean dispatchTouchEvent(MotionEvent e) {
                    return false;
                }

                @Override
                public boolean dispatchGenericMotionEvent(MotionEvent e) {
                    return false;
                }
            };
            layout.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
            ViewGroup content = activity.findViewById(android.R.id.content);
            // First, so the application's surface lies over it.
            content.addView(
                    layout,
                    0,
                    new ViewGroup.LayoutParams(
                            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        }
    }

    /** One view: its WebView and the reader its pictures go to. */
    private static final class Page {
        final long handle;
        final MutableContextWrapper context;
        Painter web;
        /** The size in device pixels, and how many make a logical one. */
        int width;
        int height;
        double scale;
        double zoom;
        boolean hidden;
        boolean javascript;
        boolean bridged;
        int background;
        String userAgent;
        /** What runs in every page as it starts loading. */
        String scripts;
        /**
         * The page's way to its view: the name of the bridge every frame is
         * given, and the function the main frame's prelude is, called with
         * {@link #secret}.
         */
        String bridge;
        String host;
        /**
         * What a message the bridge takes must carry: only the main frame's
         * prelude holds it, so a frame inside the page cannot post.
         */
        final String secret = secret();
        /** The renderer went away: the next load makes a WebView again. */
        boolean gone;
        /**
         * {@link #pageStart} as the WebView runs it before each document's
         * own scripts; null where the WebView cannot, and the start goes in
         * as the page starts instead.
         */
        ScriptHandler starting;

        HandlerThread thread;
        Handler reading;
        ImageReader reader;

        Page(long handle, JSONObject start) {
            this.handle = handle;
            this.context = new MutableContextWrapper(LjosActivity.current());
            scale = start.optDouble("scale", 1.0);
            if (!(scale > 0)) {
                scale = 1.0;
            }
            width = device(start.optDouble("width", 0));
            height = device(start.optDouble("height", 0));
            zoom = start.optDouble("zoom", 1.0);
            hidden = start.optBoolean("hidden", false);
            javascript = start.optBoolean("javascript", true);
            background = (int) start.optLong("background", 0xffffffffL);
            userAgent = start.optString("userAgent", "");
            scripts = start.optString("scripts", "");
            bridge = start.optString("bridge", "");
            host = start.optString("host", "");
        }

        static String secret() {
            byte[] bytes = new byte[32];
            new SecureRandom().nextBytes(bytes);
            StringBuilder hex = new StringBuilder();
            for (byte b : bytes) {
                hex.append(String.format("%02x", b));
            }
            return hex.toString();
        }

        /** What runs in a page as it starts: the way to its view, then the scripts. */
        String pageStart() {
            String out = "";
            if (!host.isEmpty()) {
                out = "(" + host + ")(" + JSONObject.quote(secret) + ");";
            }
            return out + scripts;
        }

        /**
         * Runs {@link #pageStart} in each new document before anything of
         * its own, where the WebView can. Run as the page starts, it came
         * after a page's first scripts at times, which found no ljosHost.
         * The WebView runs it in every frame, so it runs only in the main
         * one, as it does run as the page starts. Every origin, as a page a
         * view makes from text has none of its own.
         */
        void startEarly() {
            if (starting != null) {
                starting.remove();
                starting = null;
            }
            String start = pageStart();
            if (start.isEmpty()
                    || !WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
                return;
            }
            starting =
                    WebViewCompat.addDocumentStartJavaScript(
                            web,
                            "if(globalThis.top===globalThis){" + start + "}",
                            // Not Set.of: Android has it from API 30, the app runs from 26.
                            Collections.singleton("*"));
        }

        int device(double logical) {
            return Math.max(1, (int) Math.round(logical * scale));
        }

        ViewGroup.LayoutParams params() {
            return new FrameLayout.LayoutParams(width, height);
        }

        void make(Activity activity) {
            context.setBaseContext(activity);
            web = new Painter(context, this);
            WebSettings settings = web.getSettings();
            settings.setJavaScriptEnabled(javascript);
            settings.setDomStorageEnabled(true);
            settings.setAllowFileAccess(true);
            settings.setMediaPlaybackRequiresUserGesture(true);
            // A link that opens a window opens in this view, as there is
            // no second view to open it in.
            settings.setSupportMultipleWindows(false);
            settings.setJavaScriptCanOpenWindowsAutomatically(false);
            if (!userAgent.isEmpty()) {
                settings.setUserAgentString(userAgent);
            }
            boolean debuggable =
                    (activity.getApplicationInfo().flags & ApplicationInfo.FLAG_DEBUGGABLE) != 0;
            WebView.setWebContentsDebuggingEnabled(debuggable);
            web.setBackgroundColor(background);
            web.setInitialScale(initialScale());
            web.setWebViewClient(new Client(this));
            web.setWebChromeClient(new Chrome(this));
            bridged = false;
            addBridge();
            starting = null;
            startEarly();
            web.setVisibility(hidden ? View.INVISIBLE : View.VISIBLE);
            holder(activity).layout.addView(web, params());
            read();
        }

        /** The page's way to its view, once its pages run scripts. */
        void addBridge() {
            if (javascript && !bridged && !bridge.isEmpty()) {
                bridged = true;
                web.addJavascriptInterface(new Bridge(this), bridge);
            }
        }

        /** The WebView's scale in percent: 0 is its own, the device's. */
        int initialScale() {
            return zoom == 1.0 ? 0 : (int) Math.round(zoom * scale * 100);
        }

        /** A reader the size of the view, its pictures handed to the native side. */
        void read() {
            if (thread == null) {
                thread = new HandlerThread("LjosWebView " + handle);
                thread.start();
                reading = new Handler(thread.getLooper());
            }
            ImageReader old = reader;
            reader = ImageReader.newInstance(width, height, PixelFormat.RGBA_8888, 2);
            reader.setOnImageAvailableListener(
                    r -> {
                        Image image;
                        try {
                            image = r.acquireLatestImage();
                        } catch (IllegalStateException e) {
                            return;
                        }
                        if (image == null) {
                            return;
                        }
                        try {
                            Image.Plane plane = image.getPlanes()[0];
                            nativeFrame(
                                    handle,
                                    image.getWidth(),
                                    image.getHeight(),
                                    plane.getBuffer(),
                                    plane.getRowStride());
                        } finally {
                            image.close();
                        }
                    },
                    reading);
            if (old != null) {
                retire(old);
            }
            web.invalidate();
        }

        /**
         * Closes a reader on the thread that reads it. Closing a reader closes
         * every picture taken from it, so closed from here it would close the
         * one the listener is handing over, under it (#1457); on that thread
         * it waits for the listener to be done.
         */
        void retire(ImageReader old) {
            if (reading == null) {
                old.close();
            } else {
                reading.post(old::close);
            }
        }

        void navigate(String url) {
            if (gone) {
                remake();
            }
            web.loadUrl(url);
        }

        /** A WebView in place of one whose renderer went away. */
        void remake() {
            gone = false;
            Activity activity = LjosActivity.current();
            if (activity == null) {
                return;
            }
            ViewGroup parent = (ViewGroup) web.getParent();
            if (parent != null) {
                parent.removeView(web);
            }
            web.destroy();
            make(activity);
        }

        void call(int op, String text, double a, double b, double c) {
            switch (op) {
                case OP_NAVIGATE:
                    navigate(text);
                    break;
                case OP_BACK:
                    web.goBack();
                    break;
                case OP_FORWARD:
                    web.goForward();
                    break;
                case OP_RELOAD:
                    web.reload();
                    break;
                case OP_STOP:
                    web.stopLoading();
                    break;
                case OP_RESIZE:
                    resize(a, b, c);
                    break;
                case OP_ZOOM:
                    zoomTo(a);
                    break;
                case OP_HIDDEN:
                    hidden = a != 0;
                    web.setVisibility(hidden ? View.INVISIBLE : View.VISIBLE);
                    if (hidden) {
                        web.onPause();
                    } else {
                        web.onResume();
                        web.invalidate();
                    }
                    break;
                case OP_FOCUS:
                    focus(a != 0);
                    break;
                case OP_RUN:
                    run((long) a, text);
                    break;
                case OP_SCRIPTS:
                    scripts = text;
                    startEarly();
                    break;
                case OP_TOUCH:
                    touch((int) a, b, c);
                    break;
                case OP_WHEEL:
                    web.scrollBy((int) Math.round(-a * scale), (int) Math.round(-b * scale));
                    break;
                case OP_COMPOSE:
                    input(ic -> ic.setComposingText(text, 1));
                    break;
                case OP_COMMIT:
                    input(ic -> ic.commitText(text, 1));
                    break;
                case OP_REDRAW:
                    web.invalidate();
                    break;
                case OP_CLOSE:
                    close();
                    break;
                case OP_AGENT:
                    // The WebView loads the page again when it is told one.
                    if (!text.equals(userAgent)) {
                        userAgent = text;
                        web.getSettings().setUserAgentString(text);
                    }
                    break;
                case OP_JAVASCRIPT:
                    javascript = a != 0;
                    web.getSettings().setJavaScriptEnabled(javascript);
                    addBridge();
                    break;
                case OP_BACKGROUND:
                    background = (int) (long) a;
                    web.setBackgroundColor(background);
                    break;
                default:
                    Log.w(TAG, "unknown op " + op);
            }
        }

        void resize(double w, double h, double s) {
            if (s > 0) {
                scale = s;
            }
            int dw = device(w);
            int dh = device(h);
            if (dw == width && dh == height) {
                return;
            }
            width = dw;
            height = dh;
            web.setLayoutParams(params());
            read();
        }

        void zoomTo(double factor) {
            if (!(factor > 0) || factor == zoom) {
                return;
            }
            double by = factor / zoom;
            zoom = factor;
            web.setInitialScale(initialScale());
            // zoomBy takes only a step from 0.01 to 100.
            web.zoomBy((float) Math.max(0.01, Math.min(100, by)));
        }

        void focus(boolean focus) {
            if (focus) {
                web.setFocusable(true);
                web.setFocusableInTouchMode(true);
                web.requestFocus();
            } else {
                web.clearFocus();
                View host = LjosActivity.accessibilityHost();
                if (host != null) {
                    host.requestFocus();
                }
            }
        }

        void run(long id, String source) {
            web.evaluateJavascript(
                    source,
                    id == 0
                            ? null
                            : json -> {
                                if (alive()) {
                                    nativeScript(handle, id, json);
                                }
                            });
        }

        long downTime;

        void touch(int action, double x, double y) {
            long now = SystemClock.uptimeMillis();
            if (action == MotionEvent.ACTION_DOWN) {
                downTime = now;
            }
            boolean hover =
                    action == MotionEvent.ACTION_HOVER_MOVE || action == MotionEvent.ACTION_HOVER_EXIT;
            MotionEvent e =
                    MotionEvent.obtain(
                            hover ? now : downTime, now, action, (float) (x * scale), (float) (y * scale), 0);
            e.setSource(
                    hover
                            ? android.view.InputDevice.SOURCE_MOUSE
                            : android.view.InputDevice.SOURCE_TOUCHSCREEN);
            try {
                if (hover) {
                    web.dispatchGenericMotionEvent(e);
                } else {
                    web.dispatchTouchEvent(e);
                }
            } finally {
                e.recycle();
            }
        }

        interface Typing {
            void type(InputConnection ic);
        }

        void input(Typing typing) {
            InputConnection ic = web.onCreateInputConnection(new EditorInfo());
            if (ic != null) {
                typing.type(ic);
            }
        }

        void close() {
            open.remove(handle);
            ViewGroup parent = (ViewGroup) web.getParent();
            if (parent != null) {
                parent.removeView(web);
            }
            web.destroy();
            if (reader != null) {
                retire(reader);
                reader = null;
            }
            // After the reader's close: a quit that is safe runs what is
            // already posted first.
            if (thread != null) {
                thread.quitSafely();
                thread = null;
            }
        }

        boolean alive() {
            return open.get(handle) == this;
        }

        void event(int kind, String a, String b, int x, int y) {
            if (alive()) {
                nativeEvent(handle, kind, a, b, x, y);
            }
        }

        void history() {
            event(EV_HISTORY, null, null, web.canGoBack() ? 1 : 0, web.canGoForward() ? 1 : 0);
        }
    }

    /**
     * A WebView that draws into its page's reader rather than on screen:
     * the screen sees nothing of it, and its pictures are the reader's.
     */
    private static final class Painter extends WebView {
        private final Page page;
        /** The reader's surface refused a hardware canvas: try no more. */
        private boolean software;

        Painter(Context context, Page page) {
            super(context);
            this.page = page;
        }

        @Override
        public void draw(Canvas screen) {
            ImageReader reader = page.reader;
            if (reader == null || page.hidden) {
                return;
            }
            android.view.Surface surface = reader.getSurface();
            Canvas canvas = null;
            try {
                canvas = software ? surface.lockCanvas(null) : surface.lockHardwareCanvas();
            } catch (RuntimeException e) {
                if (!software) {
                    Log.w(TAG, "a hardware canvas was refused, drawing in software: " + e);
                    software = true;
                    invalidate();
                }
                return;
            }
            try {
                canvas.drawColor(Color.TRANSPARENT, PorterDuff.Mode.CLEAR);
                canvas.translate(-getScrollX(), -getScrollY());
                super.draw(canvas);
            } finally {
                surface.unlockCanvasAndPost(canvas);
            }
        }
    }

    /**
     * What every frame of a page sees as the bridge: it takes a message
     * only with the view's secret, which only the main frame's prelude
     * holds. Its calls come on a thread of the WebView's, so the message
     * goes on on the main thread, after what the page did before it.
     */
    private static final class Bridge {
        private final Page page;
        private final byte[] secret;

        Bridge(Page page) {
            this.page = page;
            this.secret = page.secret.getBytes(StandardCharsets.UTF_8);
        }

        @JavascriptInterface
        public void post(String secret, String json) {
            if (secret == null
                    || json == null
                    || !MessageDigest.isEqual(this.secret, secret.getBytes(StandardCharsets.UTF_8))) {
                return;
            }
            main.post(() -> page.event(EV_MESSAGE, json, null, 0, 0));
        }
    }

    private static final class Client extends WebViewClient {
        private final Page page;

        Client(Page page) {
            this.page = page;
        }

        @Override
        public void onPageStarted(WebView view, String url, Bitmap favicon) {
            page.event(EV_PAGE_STARTED, url, null, 0, 0);
            String start = page.pageStart();
            if (page.starting == null && !start.isEmpty()) {
                view.evaluateJavascript(start, null);
            }
        }

        @Override
        public void onPageFinished(WebView view, String url) {
            page.event(
                    EV_PAGE_FINISHED, url, null, view.canGoBack() ? 1 : 0, view.canGoForward() ? 1 : 0);
            view.invalidate();
        }

        @Override
        public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError error) {
            if (!request.isForMainFrame()) {
                return;
            }
            String description = error.getDescription() == null ? "" : error.getDescription().toString();
            page.event(
                    EV_MAIN_ERROR, request.getUrl().toString(), description, error.getErrorCode(), 0);
        }

        @Override
        public void onReceivedHttpError(
                WebView view, WebResourceRequest request, WebResourceResponse response) {
            if (request.isForMainFrame()) {
                page.event(
                        EV_HTTP_ERROR, request.getUrl().toString(), null, response.getStatusCode(), 0);
            }
        }

        @Override
        public void doUpdateVisitedHistory(WebView view, String url, boolean reload) {
            page.event(EV_URL, url, null, 0, 0);
            page.history();
        }

        @Override
        public boolean onRenderProcessGone(WebView view, RenderProcessGoneDetail detail) {
            page.gone = true;
            page.event(EV_RENDERER_GONE, null, null, detail.didCrash() ? 1 : 0, 0);
            // Handled: the application goes on, and the view's next page
            // makes a WebView again.
            return true;
        }
    }

    private static final class Chrome extends WebChromeClient {
        private final Page page;

        Chrome(Page page) {
            this.page = page;
        }

        @Override
        public void onProgressChanged(WebView view, int progress) {
            page.event(EV_PROGRESS, null, null, progress, 0);
            view.invalidate();
        }

        @Override
        public void onReceivedTitle(WebView view, String title) {
            page.event(EV_TITLE, title, null, 0, 0);
        }

        @Override
        public boolean onConsoleMessage(ConsoleMessage message) {
            page.event(
                    EV_CONSOLE,
                    message.message(),
                    message.sourceId(),
                    message.messageLevel().ordinal(),
                    message.lineNumber());
            return true;
        }

        @Override
        public void onCloseWindow(WebView window) {
            page.event(EV_CLOSE, null, null, 0, 0);
        }

        @Override
        public void onPermissionRequest(PermissionRequest request) {
            request.deny();
        }
    }
}
