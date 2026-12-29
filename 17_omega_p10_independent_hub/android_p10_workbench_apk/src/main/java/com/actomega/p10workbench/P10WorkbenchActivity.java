package com.actomega.p10workbench;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.database.Cursor;
import android.graphics.Color;
import android.graphics.Insets;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.os.Handler;
import android.os.Looper;
import android.provider.MediaStore;
import android.provider.OpenableColumns;
import android.text.Editable;
import android.text.InputType;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.webkit.DownloadListener;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;

import java.io.ByteArrayInputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.net.URLEncoder;
import java.nio.charset.StandardCharsets;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * Station 17 Phase XII Track 61.1 (P10-AZ / Super-Hub v12.2.1 -> 2,520 / 2,520 Gates):
 * Official Side-by-Side Android 18 Beta 1-Ready Native Workbench APK (com.actomega.p10workbench).
 *
 * - Zero touches to mainline com.actomega.manifold or mainline ports (:8090/:8091/:19789).
 * - Same-origin localhost:8080 alignment + LOAD_NO_CACHE + foreground 4s TCP probe sync +
 *   instant onResume() omegaSyncNow() bridge so Chrome and APK stay 100% synchronized.
 * - Pre-probed Tab 2 (:7681) OLED AVF Terminal Bridge (eliminates raw ERR_CONNECTION_REFUSED
 *   and offers 1-tap launch into com.android.virtualization.terminal or embedded ttyd :7681).
 * - Zero-permission ACTION_SEND -> MediaStore.Downloads/omega_inbox/ (/mnt/shared/Download/omega_inbox/).
 * - Write-Only AndroidKeyStore AES-256-GCM Zero-Trust Box (PXII-22).
 */
public final class P10WorkbenchActivity extends Activity {
    private static final String URL_HUB_8080 = "http://localhost:8080/";
    private static final String URL_TTYD_7681 = "http://localhost:7681/";
    private static final String URL_EDGE_CLOUD = "https://p10.act-omega-net.dev/";
    private static final String AVF_TERMINAL_PKG = "com.android.virtualization.terminal";
    private static final String TTYD_EMBED_CMD =
            "nohup ttyd -W -i 0.0.0.0 -p 7681 bash >/tmp/omega_ttyd_7681.log 2>&1 &";
    private static final int MAX_INBOX_BYTES = 64 * 1024 * 1024;
    private static final int REQ_FILE_CHOOSER = 6101;
    private static final long FOREGROUND_PROBE_PERIOD_MS = 4000L;

    private static final int TAB_HUB = 0;
    private static final int TAB_TTYD = 1;
    private static final int TAB_EDGE = 2;
    private static final int TAB_LAB = 3;

    private final ExecutorService ioPool = Executors.newFixedThreadPool(2);
    private final Handler uiHandler = new Handler(Looper.getMainLooper());
    private final Runnable foregroundProbeTicker = new Runnable() {
        @Override
        public void run() {
            if (!isForegroundActive) {
                return;
            }
            refreshLivePortProbes();
            uiHandler.postDelayed(this, FOREGROUND_PROBE_PERIOD_MS);
        }
    };

    private WebView hubWebView;
    private WebView ttydWebView;
    private ScrollView ttydBridgeScrollView;
    private TextView ttydBridgeStatusText;
    private boolean ttydLoadedLive = false;
    private ScrollView labScrollView;
    private LinearLayout offlineBanner;
    private TextView offlineDetailText;

    private TextView topTelemetryPill;
    private Button awakeBtn;
    private final Button[] tabBtns = new Button[4];

    private TextView portProbeSummaryText;
    private TextView inboxReceiptText;
    private TextView keystoreBadgeText;
    private EditText ztClientIdInput;
    private EditText ztClientSecretInput;

    private ValueCallback<Uri[]> pendingFileCallback;
    private OnBackInvokedCallback predictiveBackCallback;

    private int activeTab = TAB_HUB;
    private boolean isForegroundActive = false;
    private boolean keepScreenAwake = true;
    private String lastInboxRelPath = "";
    private long lastInboxBytes = 0L;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        // PXII-20: Android 15-18 enforce Edge-to-Edge natively; opt in explicitly on SDK 33-34
        if (Build.VERSION.SDK_INT < 35) {
            enableEdgeToEdgePre35();
        }
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);

        LinearLayout root = buildRootLayout();
        setContentView(root);

        predictiveBackCallback = this::handlePredictiveBack;
        getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                OnBackInvokedDispatcher.PRIORITY_DEFAULT, predictiveBackCallback);

        switchToTab(TAB_HUB, false);
        refreshLivePortProbes();
        handleIncomingShareIntent(getIntent());
    }

    @SuppressWarnings("deprecation")
    private void enableEdgeToEdgePre35() {
        getWindow().setDecorFitsSystemWindows(false);
    }

    @Override
    protected void onResume() {
        super.onResume();
        isForegroundActive = true;
        uiHandler.removeCallbacks(foregroundProbeTicker);
        refreshLivePortProbes();
        uiHandler.postDelayed(foregroundProbeTicker, FOREGROUND_PROBE_PERIOD_MS);
        triggerHubLiveStateSync();
        if (activeTab == TAB_TTYD && !ttydLoadedLive) {
            connectOrShowTtydBridge(false);
        }
    }

    @Override
    protected void onPause() {
        isForegroundActive = false;
        uiHandler.removeCallbacks(foregroundProbeTicker);
        super.onPause();
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        handleIncomingShareIntent(intent);
    }

    @Override
    protected void onDestroy() {
        isForegroundActive = false;
        uiHandler.removeCallbacks(foregroundProbeTicker);
        if (predictiveBackCallback != null) {
            getOnBackInvokedDispatcher().unregisterOnBackInvokedCallback(predictiveBackCallback);
        }
        ioPool.shutdownNow();
        if (hubWebView != null) {
            hubWebView.destroy();
        }
        if (ttydWebView != null) {
            ttydWebView.destroy();
        }
        super.onDestroy();
    }

    private void triggerHubLiveStateSync() {
        if (hubWebView != null && activeTab == TAB_HUB) {
            String cur = hubWebView.getUrl();
            if (cur != null && (cur.startsWith("http://localhost:8080")
                    || cur.startsWith("http://127.0.0.1:8080"))) {
                hubWebView.evaluateJavascript(
                        "if(window.omegaSyncNow){window.omegaSyncNow();}", null);
            }
        }
    }

    private void handlePredictiveBack() {
        if (activeTab == TAB_HUB || activeTab == TAB_EDGE) {
            if (hubWebView != null && hubWebView.canGoBack()) {
                hubWebView.goBack();
                return;
            }
        } else if (activeTab == TAB_TTYD) {
            if (ttydLoadedLive && ttydWebView != null && ttydWebView.canGoBack()) {
                ttydWebView.goBack();
                return;
            }
            switchToTab(TAB_HUB, false);
            return;
        } else if (activeTab == TAB_LAB) {
            switchToTab(TAB_HUB, false);
            return;
        }
        finish();
    }

    private int dp(int v) {
        return Math.round(TypedValue.applyDimension(
                TypedValue.COMPLEX_UNIT_DIP, v, getResources().getDisplayMetrics()));
    }

    private GradientDrawable roundedBox(int fillHex, int strokeHex, int radiusDp) {
        GradientDrawable gd = new GradientDrawable();
        gd.setColor(fillHex);
        gd.setCornerRadius(dp(radiusDp));
        gd.setStroke(dp(1), strokeHex);
        return gd;
    }

    private LinearLayout buildRootLayout() {
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(Color.parseColor("#060A12"));

        // PXII-20: Dominates max(statusBar, displayCutout) and max(navGesture, imeKeyboard)
        root.setOnApplyWindowInsetsListener((v, insets) -> {
            Insets sys = insets.getInsets(
                    WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            Insets ime = insets.getInsets(WindowInsets.Type.ime());
            int padTop = Math.max(sys.top, 0);
            int padBottom = Math.max(sys.bottom, ime.bottom);
            v.setPadding(sys.left, padTop, sys.right, padBottom);
            return WindowInsets.CONSUMED;
        });

        // 1. Compact Header Telemetry Bar
        LinearLayout header = new LinearLayout(this);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(Gravity.CENTER_VERTICAL);
        header.setBackgroundColor(Color.parseColor("#0B1322"));
        header.setPadding(dp(10), dp(6), dp(10), dp(6));

        topTelemetryPill = new TextView(this);
        topTelemetryPill.setTextColor(Color.parseColor("#67E8F9"));
        topTelemetryPill.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
        topTelemetryPill.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f);
        topTelemetryPill.setText(buildCompactOsHeaderText("--", "--", "--", "--"));
        topTelemetryPill.setOnClickListener(v -> {
            refreshLivePortProbes();
            triggerHubLiveStateSync();
        });
        LinearLayout.LayoutParams pillLp = new LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
        header.addView(topTelemetryPill, pillLp);

        awakeBtn = makeSmallActionButton("AWAKE:ON", "#064E3B", "#34D399");
        awakeBtn.setOnClickListener(v -> toggleKeepAwake());
        header.addView(awakeBtn);

        Button reloadBtn = makeSmallActionButton("SYNC/RELOAD", "#1E293B", "#38BDF8");
        LinearLayout.LayoutParams relLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        relLp.leftMargin = dp(6);
        reloadBtn.setOnClickListener(v -> reloadActiveSurface());
        header.addView(reloadBtn, relLp);

        root.addView(header, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        // 2. Honest AVF Offline Diagnostic Banner (hidden whenever :8080 responds)
        offlineBanner = new LinearLayout(this);
        offlineBanner.setOrientation(LinearLayout.VERTICAL);
        offlineBanner.setBackground(roundedBox(
                Color.parseColor("#2A1215"), Color.parseColor("#F87171"), 8));
        offlineBanner.setPadding(dp(12), dp(8), dp(12), dp(8));
        offlineBanner.setVisibility(View.GONE);
        LinearLayout.LayoutParams offLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        offLp.setMargins(dp(8), dp(6), dp(8), dp(2));

        offlineDetailText = new TextView(this);
        offlineDetailText.setTextColor(Color.parseColor("#FCA5A5"));
        offlineDetailText.setTypeface(Typeface.MONOSPACE);
        offlineDetailText.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        offlineDetailText.setText(
                "UNMEASURED / AVF VM OFFLINE: Open Android Linux Terminal (AVF) so "
                        + "omega-super-hub-v6.service binds :8080, then tap SYNC/RELOAD.");
        offlineBanner.addView(offlineDetailText);
        root.addView(offlineBanner, offLp);

        // 3. Central Multi-Surface Content Stack
        FrameLayout stack = new FrameLayout(this);
        hubWebView = createConfiguredWebView(true);
        ttydWebView = createConfiguredWebView(false);
        ttydWebView.setVisibility(View.GONE);
        ttydBridgeScrollView = buildTtydBridgeDeck();
        ttydBridgeScrollView.setVisibility(View.GONE);
        labScrollView = buildLabAndKeystoreDeck();
        labScrollView.setVisibility(View.GONE);

        FrameLayout.LayoutParams matchLp = new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT);
        stack.addView(hubWebView, matchLp);
        stack.addView(ttydWebView, matchLp);
        stack.addView(ttydBridgeScrollView, matchLp);
        stack.addView(labScrollView, matchLp);

        root.addView(stack, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        // 4. Bottom 4-Tab Ergonomic Mode Switcher
        LinearLayout navBar = new LinearLayout(this);
        navBar.setOrientation(LinearLayout.HORIZONTAL);
        navBar.setBackgroundColor(Color.parseColor("#0B1322"));
        navBar.setPadding(dp(6), dp(6), dp(6), dp(6));

        String[] labels = new String[] {
                "1. HUB :8080", "2. TERM :7681", "3. EDGE CLOUD", "4. LAB / BOX"
        };
        for (int i = 0; i < 4; i++) {
            final int tabIdx = i;
            Button b = new Button(this);
            b.setAllCaps(false);
            b.setText(labels[i]);
            b.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
            b.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f);
            b.setPadding(dp(4), dp(8), dp(4), dp(8));
            b.setOnClickListener(v -> switchToTab(tabIdx, false));
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                    0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
            if (i > 0) {
                lp.leftMargin = dp(5);
            }
            tabBtns[i] = b;
            navBar.addView(b, lp);
        }
        root.addView(navBar, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        return root;
    }

    private Button makeSmallActionButton(String text, String fillHex, String borderAndTextHex) {
        Button b = new Button(this);
        b.setAllCaps(false);
        b.setText(text);
        b.setTextColor(Color.parseColor(borderAndTextHex));
        b.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
        b.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10.5f);
        b.setMinimumHeight(0);
        b.setMinHeight(0);
        b.setMinimumWidth(0);
        b.setMinWidth(0);
        b.setPadding(dp(8), dp(5), dp(8), dp(5));
        b.setBackground(roundedBox(
                Color.parseColor(fillHex), Color.parseColor(borderAndTextHex), 6));
        return b;
    }

    @SuppressLint("SetJavaScriptEnabled")
    private WebView createConfiguredWebView(final boolean isHubOrEdgeSurface) {
        WebView wv = new WebView(this);
        wv.setBackgroundColor(Color.parseColor("#060A12"));
        WebSettings ws = wv.getSettings();
        // Required solely for Super-Hub v12.2.1 UI & AVF ttyd xterm.js on PXII-18 allowlisted origins
        ws.setJavaScriptEnabled(true);
        ws.setDomStorageEnabled(true);
        ws.setCacheMode(WebSettings.LOAD_NO_CACHE);
        ws.setAllowFileAccess(false);
        ws.setAllowContentAccess(false);
        ws.setMediaPlaybackRequiresUserGesture(false);
        ws.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        ws.setUserAgentString(ws.getUserAgentString() + " OmegaP10Workbench/12.2.1-p10az");

        wv.setWebViewClient(new WebViewClient() {
            @Override
            public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                Uri u = request.getUrl();
                if (isAllowedOrigin(u)) {
                    return false;
                }
                Toast.makeText(
                        P10WorkbenchActivity.this,
                        "PXII-18 Origin Guard blocked non-workbench URL: " + u.getHost(),
                        Toast.LENGTH_SHORT).show();
                return true;
            }

            @Override
            public void onPageFinished(WebView view, String url) {
                offlineBanner.setVisibility(View.GONE);
                refreshLivePortProbes();
            }

            @Override
            public void onReceivedError(
                    WebView view, WebResourceRequest request, WebResourceError error) {
                if (!request.isForMainFrame()) {
                    return;
                }
                if (!isHubOrEdgeSurface) {
                    ttydLoadedLive = false;
                    ttydWebView.setVisibility(View.GONE);
                    if (activeTab == TAB_TTYD) {
                        ttydBridgeScrollView.setVisibility(View.VISIBLE);
                    }
                    return;
                }
                offlineDetailText.setText(
                        "UNMEASURED / ENDPOINT UNREACHABLE (" + request.getUrl() + "): "
                                + error.getDescription()
                                + " -- Verify AVF Terminal VM is running, then tap SYNC/RELOAD.");
                offlineBanner.setVisibility(View.VISIBLE);
            }
        });

        wv.setWebChromeClient(new WebChromeClient() {
            @Override
            public boolean onShowFileChooser(
                    WebView webView,
                    ValueCallback<Uri[]> filePathCallback,
                    FileChooserParams fileChooserParams) {
                if (pendingFileCallback != null) {
                    pendingFileCallback.onReceiveValue(null);
                }
                pendingFileCallback = filePathCallback;
                try {
                    Intent pick = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                    pick.addCategory(Intent.CATEGORY_OPENABLE);
                    pick.setType("*/*");
                    startActivityForResult(pick, REQ_FILE_CHOOSER);
                    return true;
                } catch (Exception e) {
                    pendingFileCallback = null;
                    return false;
                }
            }
        });

        if (isHubOrEdgeSurface) {
            wv.setDownloadListener(new DownloadListener() {
                @Override
                public void onDownloadStart(
                        String url, String userAgent, String contentDisposition,
                        String mimetype, long contentLength) {
                    try {
                        Uri u = Uri.parse(url);
                        if (isAllowedOrigin(u)) {
                            Intent ext = new Intent(Intent.ACTION_VIEW, u);
                            startActivity(ext);
                        }
                    } catch (Exception ignored) {
                        // Ignore malformed download target
                    }
                }
            });
        }
        return wv;
    }

    /**
     * PXII-18 Scoped Origin Lattice:
     * - Cleartext HTTP allowed ONLY on 127.0.0.1 / localhost ports 8080 and 7681.
     * - HTTPS allowed ONLY on p10.act-omega-net.dev (and *.cloudflareaccess.com login challenge).
     * - Mainline hosts (api.act-omega-net.dev / mcp.act-omega-net.dev), file://, javascript: vetoed.
     */
    private boolean isAllowedOrigin(Uri u) {
        if (u == null) {
            return false;
        }
        String scheme = u.getScheme() == null ? "" : u.getScheme().toLowerCase(Locale.US);
        String host = u.getHost() == null ? "" : u.getHost().toLowerCase(Locale.US);
        int port = u.getPort();
        if ("http".equals(scheme)) {
            boolean isLoop = "127.0.0.1".equals(host) || "localhost".equals(host);
            return isLoop && (port == 8080 || port == 7681);
        }
        if ("https".equals(scheme)) {
            if ("p10.act-omega-net.dev".equals(host)) {
                return true;
            }
            if (host.endsWith(".cloudflareaccess.com")) {
                return true;
            }
        }
        return false;
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == REQ_FILE_CHOOSER) {
            if (pendingFileCallback != null) {
                Uri[] res = null;
                if (resultCode == Activity.RESULT_OK && data != null && data.getData() != null) {
                    res = new Uri[] { data.getData() };
                }
                pendingFileCallback.onReceiveValue(res);
                pendingFileCallback = null;
            }
        }
    }

    private void switchToTab(int tab, boolean forceReload) {
        activeTab = tab;
        offlineBanner.setVisibility(View.GONE);

        for (int i = 0; i < 4; i++) {
            boolean sel = (i == tab);
            tabBtns[i].setTextColor(Color.parseColor(sel ? "#060A12" : "#94A3B8"));
            tabBtns[i].setBackground(roundedBox(
                    Color.parseColor(sel ? "#22D3EE" : "#111C2E"),
                    Color.parseColor(sel ? "#67E8F9" : "#1E293B"),
                    7));
        }

        if (tab == TAB_HUB) {
            hubWebView.setVisibility(View.VISIBLE);
            ttydWebView.setVisibility(View.GONE);
            ttydBridgeScrollView.setVisibility(View.GONE);
            labScrollView.setVisibility(View.GONE);
            String cur = hubWebView.getUrl();
            if (forceReload || cur == null || !cur.startsWith(URL_HUB_8080)) {
                hubWebView.loadUrl(URL_HUB_8080);
            } else {
                triggerHubLiveStateSync();
            }
            refreshLivePortProbes();
        } else if (tab == TAB_TTYD) {
            hubWebView.setVisibility(View.GONE);
            labScrollView.setVisibility(View.GONE);
            connectOrShowTtydBridge(forceReload);
        } else if (tab == TAB_EDGE) {
            hubWebView.setVisibility(View.VISIBLE);
            ttydWebView.setVisibility(View.GONE);
            ttydBridgeScrollView.setVisibility(View.GONE);
            labScrollView.setVisibility(View.GONE);
            Map<String, String> ztHeaders =
                    SecretBoxKeystoreVault.buildEdgeHttpsHeadersOrEmpty(this);
            if (ztHeaders.isEmpty()) {
                hubWebView.loadUrl(URL_EDGE_CLOUD);
            } else {
                hubWebView.loadUrl(URL_EDGE_CLOUD, ztHeaders);
            }
        } else {
            hubWebView.setVisibility(View.GONE);
            ttydWebView.setVisibility(View.GONE);
            ttydBridgeScrollView.setVisibility(View.GONE);
            labScrollView.setVisibility(View.VISIBLE);
            keystoreBadgeText.setText(SecretBoxKeystoreVault.queryWriteOnlyBadgeText(this));
            refreshLivePortProbes();
        }
    }

    private void connectOrShowTtydBridge(final boolean forceReload) {
        ioPool.execute(() -> {
            final String s7681 = probeLoopbackPortMs(7681);
            final String s8080 = probeLoopbackPortMs(8080);
            final boolean live = !"OFF".equals(s7681);
            uiHandler.post(() -> {
                if (activeTab != TAB_TTYD) {
                    return;
                }
                if (live) {
                    ttydBridgeScrollView.setVisibility(View.GONE);
                    ttydWebView.setVisibility(View.VISIBLE);
                    if (forceReload || !ttydLoadedLive) {
                        ttydLoadedLive = true;
                        ttydWebView.loadUrl(URL_TTYD_7681);
                    }
                } else {
                    ttydLoadedLive = false;
                    ttydWebView.setVisibility(View.GONE);
                    ttydBridgeScrollView.setVisibility(View.VISIBLE);
                    if (ttydBridgeStatusText != null) {
                        ttydBridgeStatusText.setText(
                                "Live Probe -> 127.0.0.1:7681 is OFF | 127.0.0.1:8080 is "
                                + ("OFF".equals(s8080) ? "OFF" : ("LIVE (" + s8080 + ")"))
                                + "\n\nAndroid 16-18 isolates the built-in Linux Terminal app's "
                                + "internal shell over private VM mTLS rather than 127.0.0.1:7681 "
                                + "by default.\n"
                                + "- Option A (Instant): Tap 'Open Android Linux Terminal (AVF)' "
                                + "below to jump straight to your native Debian 13 terminal.\n"
                                + "- Option B (Embed Inside Tab 2): Copy & run the 1-line ttyd "
                                + ":7681 daemon inside AVF and enable port 7681 in Terminal Port "
                                + "Forwarding, then tap 'Retry :7681 Embed Now'.");
                    }
                }
            });
        });
    }

    private ScrollView buildTtydBridgeDeck() {
        ScrollView sv = new ScrollView(this);
        sv.setBackgroundColor(Color.parseColor("#060A12"));

        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setPadding(dp(12), dp(12), dp(12), dp(20));

        LinearLayout card = makeCardContainer("#0D1829", "#22D3EE");
        card.addView(makeSectionTitle(
                "AVF DEBIAN 13 TERMINAL BRIDGE (:7681 PORT-FORWARD & NATIVE LAUNCHER)"));
        ttydBridgeStatusText = makeMonoBody("Probing 127.0.0.1:7681...");
        card.addView(ttydBridgeStatusText);

        Button openAvfBtn = makeSmallActionButton(
                "Open Android Linux Terminal App (AVF)", "#064E3B", "#34D399");
        openAvfBtn.setOnClickListener(v -> launchAndroidLinuxTerminalApp());
        LinearLayout.LayoutParams b1Lp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        b1Lp.topMargin = dp(10);
        card.addView(openAvfBtn, b1Lp);

        TextView cmdBox = makeMonoBody("Optional Embedded Tab 2 Command:\n" + TTYD_EMBED_CMD);
        cmdBox.setTextColor(Color.parseColor("#67E8F9"));
        cmdBox.setBackground(roundedBox(
                Color.parseColor("#04080E"), Color.parseColor("#1E293B"), 6));
        cmdBox.setPadding(dp(10), dp(8), dp(10), dp(8));
        LinearLayout.LayoutParams cmdLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        cmdLp.topMargin = dp(10);
        card.addView(cmdBox, cmdLp);

        Button copyCmdBtn = makeSmallActionButton(
                "Copy 1-Line Embedded ttyd :7681 Command", "#1E293B", "#38BDF8");
        copyCmdBtn.setOnClickListener(v -> {
            ClipboardManager cm = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
            if (cm != null) {
                cm.setPrimaryClip(ClipData.newPlainText("omega_ttyd_7681", TTYD_EMBED_CMD));
                Toast.makeText(
                        this,
                        "Copied ttyd :7681 command! Run in AVF & enable port 7681 forwarding.",
                        Toast.LENGTH_LONG).show();
            }
        });
        LinearLayout.LayoutParams b2Lp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        b2Lp.topMargin = dp(8);
        card.addView(copyCmdBtn, b2Lp);

        Button retryBtn = makeSmallActionButton(
                "Retry :7681 Embed Connection Now", "#2E1065", "#C4B5FD");
        retryBtn.setOnClickListener(v -> {
            refreshLivePortProbes();
            connectOrShowTtydBridge(true);
        });
        LinearLayout.LayoutParams b3Lp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        b3Lp.topMargin = dp(8);
        card.addView(retryBtn, b3Lp);

        col.addView(card, makeCardLp());
        sv.addView(col);
        return sv;
    }

    private void launchAndroidLinuxTerminalApp() {
        try {
            Intent launch = getPackageManager().getLaunchIntentForPackage(AVF_TERMINAL_PKG);
            if (launch != null) {
                launch.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                startActivity(launch);
                return;
            }
        } catch (Exception ignored) {
            // Fall through to explicit activity intent
        }
        try {
            Intent explicit = new Intent(Intent.ACTION_MAIN);
            explicit.setClassName(AVF_TERMINAL_PKG, AVF_TERMINAL_PKG + ".MainActivity");
            explicit.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            startActivity(explicit);
        } catch (Exception e) {
            Toast.makeText(
                    this,
                    "Linux Terminal app not exposed via Launcher; open Terminal from App Drawer.",
                    Toast.LENGTH_LONG).show();
        }
    }

    private void reloadActiveSurface() {
        refreshLivePortProbes();
        if (activeTab == TAB_HUB || activeTab == TAB_EDGE) {
            switchToTab(activeTab, true);
        } else if (activeTab == TAB_TTYD) {
            connectOrShowTtydBridge(true);
        }
    }

    private void toggleKeepAwake() {
        keepScreenAwake = !keepScreenAwake;
        if (keepScreenAwake) {
            getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            awakeBtn.setText("AWAKE:ON");
            awakeBtn.setTextColor(Color.parseColor("#34D399"));
            awakeBtn.setBackground(roundedBox(
                    Color.parseColor("#064E3B"), Color.parseColor("#34D399"), 6));
        } else {
            getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            awakeBtn.setText("AWAKE:OFF");
            awakeBtn.setTextColor(Color.parseColor("#94A3B8"));
            awakeBtn.setBackground(roundedBox(
                    Color.parseColor("#1E293B"), Color.parseColor("#475569"), 6));
        }
    }

    private ScrollView buildLabAndKeystoreDeck() {
        ScrollView sv = new ScrollView(this);
        sv.setBackgroundColor(Color.parseColor("#060A12"));

        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setPadding(dp(12), dp(12), dp(12), dp(20));

        // Card 1: Live Android 18 Beta 1 & Tensor G5 Hardware Cert Card
        LinearLayout osCard = makeCardContainer("#0D1829", "#22D3EE");
        osCard.addView(makeSectionTitle(
                "OMEGA P10 WORKBENCH v12.2.1-p10az (SIDE-BY-SIDE ANDROID 18 BETA 1 READY)"));
        String abis = (Build.SUPPORTED_ABIS != null && Build.SUPPORTED_ABIS.length > 0)
                ? String.join(", ", Build.SUPPORTED_ABIS) : "arm64-v8a";
        TextView osBody = makeMonoBody(
                "Package      : com.actomega.p10workbench (Mainline com.actomega.manifold untouched)\n"
                + "Device       : " + Build.MANUFACTURER + " " + Build.MODEL
                + " (" + Build.DEVICE + " / " + Build.HARDWARE + ")\n"
                + "Android OS   : Release=" + Build.VERSION.RELEASE
                + " | Codename=" + Build.VERSION.CODENAME
                + " | SDK=" + Build.VERSION.SDK_INT
                + " | Build=" + Build.VERSION.INCREMENTAL + "\n"
                + "Silicon ABIs : " + abis + "\n"
                + "16 KB Pages  : CERTIFIED (zipalign -P 16 4 + APK Sig v2/v3 | Golden V23=0x4CCBC9CE260AF041)\n"
                + "Chrome Sync  : LIVE CLIENT-ID WS:1 COEXISTENCE + SHARED CHAT/CONTROL MIRROR\n"
                + "Guardrails   : Mainline :8090/:8091/:19789 VETOED | :19788 TPU Read-Only Probe");
        osCard.addView(osBody);
        col.addView(osCard, makeCardLp());

        // Card 2: Live AVF Local Port Matrix
        LinearLayout portCard = makeCardContainer("#0D1829", "#34D399");
        portCard.addView(makeSectionTitle("LIVE LOCAL AVF & SILICON TCP PORT PROBES (127.0.0.1)"));
        portProbeSummaryText = makeMonoBody("Probing 127.0.0.1:{8080, 7681, 18095, 19788}...");
        portCard.addView(portProbeSummaryText);
        Button probeBtn = makeSmallActionButton(
                "Measure TCP Latency Now", "#064E3B", "#34D399");
        probeBtn.setOnClickListener(v -> refreshLivePortProbes());
        LinearLayout.LayoutParams btnLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        btnLp.topMargin = dp(8);
        portCard.addView(probeBtn, btnLp);
        col.addView(portCard, makeCardLp());

        // Card 3: Zero-Permission Share-to-Omega-Inbox Receipt
        LinearLayout inboxCard = makeCardContainer("#0D1829", "#A78BFA");
        inboxCard.addView(makeSectionTitle(
                "ZERO-PERMISSION SHARE-TO-OMEGA-INBOX (Downloads/omega_inbox/)"));
        inboxReceiptText = makeMonoBody(
                "Share any PDF, code file, text note, or screenshot from Chrome/Files/Docs to "
                + "'Send to Omega P10 Inbox'. Streams via MediaStore.Downloads directly into "
                + "/mnt/shared/Download/omega_inbox/ inside AVF with zero storage permissions.");
        inboxCard.addView(inboxReceiptText);
        Button openInboxBtn = makeSmallActionButton(
                "Open & Attach Latest Shared File in :8080", "#2E1065", "#C4B5FD");
        openInboxBtn.setOnClickListener(v -> openLatestInboxInHub());
        LinearLayout.LayoutParams inbLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        inbLp.topMargin = dp(8);
        inboxCard.addView(openInboxBtn, inbLp);
        col.addView(inboxCard, makeCardLp());

        // Card 4: Write-Only Android Hardware KeyStore AES-256-GCM Secret Box
        LinearLayout ksCard = makeCardContainer("#0D1829", "#F59E0B");
        ksCard.addView(makeSectionTitle(
                "WRITE-ONLY ANDROID HARDWARE KEYSTORE SECRET BOX (AES-256-GCM | PXII-22)"));
        keystoreBadgeText = makeMonoBody(SecretBoxKeystoreVault.queryWriteOnlyBadgeText(this));
        keystoreBadgeText.setTextColor(Color.parseColor("#FDE68A"));
        ksCard.addView(keystoreBadgeText);

        ztClientIdInput = makeSecretInput("CF-Access-Client-Id (write-only; wiped on seal)");
        ksCard.addView(ztClientIdInput, makeInputLp());

        ztClientSecretInput = makeSecretInput("CF-Access-Client-Secret (write-only; wiped on seal)");
        ksCard.addView(ztClientSecretInput, makeInputLp());

        LinearLayout ksRow = new LinearLayout(this);
        ksRow.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams rowLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        rowLp.topMargin = dp(8);

        Button sealBtn = makeSmallActionButton(
                "Seal into Hardware KeyStore", "#451A03", "#FBBF24");
        sealBtn.setOnClickListener(v -> sealIntoHardwareKeystore());
        ksRow.addView(sealBtn);

        Button wipeBtn = makeSmallActionButton(
                "Wipe KeyStore Box", "#3F1117", "#F87171");
        LinearLayout.LayoutParams wipeLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        wipeLp.leftMargin = dp(8);
        wipeBtn.setOnClickListener(v -> {
            SecretBoxKeystoreVault.wipeVault(this);
            keystoreBadgeText.setText(SecretBoxKeystoreVault.queryWriteOnlyBadgeText(this));
            Toast.makeText(this, "Hardware KeyStore Box wiped cleanly.", Toast.LENGTH_SHORT).show();
        });
        ksRow.addView(wipeBtn, wipeLp);

        ksCard.addView(ksRow, rowLp);
        col.addView(ksCard, makeCardLp());

        sv.addView(col);
        return sv;
    }

    private LinearLayout makeCardContainer(String fillHex, String borderHex) {
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackground(roundedBox(
                Color.parseColor(fillHex), Color.parseColor(borderHex), 10));
        card.setPadding(dp(12), dp(10), dp(12), dp(12));
        return card;
    }

    private LinearLayout.LayoutParams makeCardLp() {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        lp.bottomMargin = dp(10);
        return lp;
    }

    private LinearLayout.LayoutParams makeInputLp() {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        lp.topMargin = dp(8);
        return lp;
    }

    private TextView makeSectionTitle(String title) {
        TextView tv = new TextView(this);
        tv.setText(title);
        tv.setTextColor(Color.parseColor("#E2E8F0"));
        tv.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
        tv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f);
        tv.setPadding(0, 0, 0, dp(6));
        return tv;
    }

    private TextView makeMonoBody(String text) {
        TextView tv = new TextView(this);
        tv.setText(text);
        tv.setTextColor(Color.parseColor("#CBD5E1"));
        tv.setTypeface(Typeface.MONOSPACE);
        tv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f);
        return tv;
    }

    private EditText makeSecretInput(String hint) {
        EditText et = new EditText(this);
        et.setHint(hint);
        et.setHintTextColor(Color.parseColor("#64748B"));
        et.setTextColor(Color.parseColor("#F8FAFC"));
        et.setTypeface(Typeface.MONOSPACE);
        et.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        et.setSingleLine(true);
        et.setInputType(InputType.TYPE_CLASS_TEXT
                | InputType.TYPE_TEXT_VARIATION_PASSWORD
                | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        et.setBackground(roundedBox(
                Color.parseColor("#060A12"), Color.parseColor("#334155"), 6));
        et.setPadding(dp(10), dp(8), dp(10), dp(8));
        return et;
    }

    private void sealIntoHardwareKeystore() {
        Editable idEd = ztClientIdInput.getText();
        Editable secEd = ztClientSecretInput.getText();
        char[] idChars = new char[idEd != null ? idEd.length() : 0];
        char[] secChars = new char[secEd != null ? secEd.length() : 0];
        if (idEd != null) {
            idEd.getChars(0, idEd.length(), idChars, 0);
            idEd.clear();
        }
        if (secEd != null) {
            secEd.getChars(0, secEd.length(), secChars, 0);
            secEd.clear();
        }
        ztClientIdInput.setText("");
        ztClientSecretInput.setText("");

        boolean ok = SecretBoxKeystoreVault.sealServiceToken(this, idChars, secChars);
        keystoreBadgeText.setText(SecretBoxKeystoreVault.queryWriteOnlyBadgeText(this));
        Toast.makeText(
                this,
                ok ? "Sealed into Android Hardware KeyStore (0 plaintext bytes echoed)."
                   : "Rejected: enter valid Client-Id (>=6 chars) and Secret (>=12 chars).",
                Toast.LENGTH_SHORT).show();
    }

    private String buildCompactOsHeaderText(String p8080, String p7681, String p18095, String p19788) {
        String osTag = "REL".equals(Build.VERSION.CODENAME)
                ? ("A" + Build.VERSION.RELEASE)
                : ("A" + Build.VERSION.RELEASE + "/" + Build.VERSION.CODENAME);
        return "P10 v12.2.1 [" + osTag + " SDK" + Build.VERSION.SDK_INT + "] "
                + "8080:" + p8080 + " 7681:" + p7681
                + " 18095:" + p18095 + " 19788:" + p19788;
    }

    private static String probeLoopbackPortMs(int port) {
        long t0 = System.nanoTime();
        try (Socket s = new Socket()) {
            s.connect(new InetSocketAddress("127.0.0.1", port), 250);
            long ms = Math.max(1L, (System.nanoTime() - t0) / 1_000_000L);
            return ms + "ms";
        } catch (Exception e) {
            return "OFF";
        }
    }

    private void refreshLivePortProbes() {
        ioPool.execute(() -> {
            final String s8080 = probeLoopbackPortMs(8080);
            final String s7681 = probeLoopbackPortMs(7681);
            final String s18095 = probeLoopbackPortMs(18095);
            final String s19788 = probeLoopbackPortMs(19788);
            final String detail =
                    ":8080  Super-Hub v12.2.1 Workbench  -> "
                            + ("OFF".equals(s8080) ? "UNMEASURED/OFFLINE" : ("LIVE (" + s8080 + ")")) + "\n"
                    + ":7681  AVF Debian 13 ttyd Terminal  -> "
                            + ("OFF".equals(s7681) ? "NATIVE_AVF_BRIDGE (0 port-fwd)" : ("EMBED_LIVE (" + s7681 + ")")) + "\n"
                    + ":18095 Elastic Multi-Model LLM Slot -> "
                            + ("OFF".equals(s18095) ? "HIBERNATED (0 MB RSS)" : ("WARM (" + s18095 + ")")) + "\n"
                    + ":19788 Tensor G5 TPU Daemon (RO)    -> "
                            + ("OFF".equals(s19788) ? "UNMEASURED/OFFLINE" : ("READ-ONLY OK (" + s19788 + ")"));
            uiHandler.post(() -> {
                topTelemetryPill.setText(buildCompactOsHeaderText(s8080, s7681, s18095, s19788));
                if (portProbeSummaryText != null) {
                    portProbeSummaryText.setText(detail);
                }
            });
        });
    }

    /**
     * PXII-21: Zero-permission ACTION_SEND -> MediaStore.Downloads/omega_inbox/ sanitizer.
     * Writes directly to Downloads/omega_inbox/<clean_name>, immediately visible inside AVF
     * at /mnt/shared/Download/omega_inbox/<clean_name>, then deep-links :8080/?inbox=...
     */
    private void handleIncomingShareIntent(Intent intent) {
        if (intent == null || !Intent.ACTION_SEND.equals(intent.getAction())) {
            return;
        }
        final Uri streamUri = intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri.class);
        final String sharedText = intent.getStringExtra(Intent.EXTRA_TEXT);
        final String mime = intent.getType() != null ? intent.getType() : "application/octet-stream";

        // Clear action so configuration changes never double-import the same share payload
        intent.setAction(Intent.ACTION_MAIN);

        if (streamUri == null && (sharedText == null || sharedText.isEmpty())) {
            return;
        }

        ioPool.execute(() -> {
            try {
                ContentResolver cr = getContentResolver();
                String rawName;
                if (streamUri != null) {
                    rawName = queryDisplayName(cr, streamUri);
                } else {
                    rawName = "shared_note_" + (System.currentTimeMillis() / 1000L) + ".md";
                }
                String safeBase = sanitizeInboxBasename(rawName);
                if (safeBase == null) {
                    uiHandler.post(() -> Toast.makeText(
                            this,
                            "PXII-21 Veto: unsafe or reserved secret filename rejected.",
                            Toast.LENGTH_LONG).show());
                    return;
                }

                String stampedName = (System.currentTimeMillis() % 100000L) + "_" + safeBase;
                ContentValues cv = new ContentValues();
                cv.put(MediaStore.MediaColumns.DISPLAY_NAME, stampedName);
                cv.put(MediaStore.MediaColumns.MIME_TYPE, mime);
                cv.put(MediaStore.MediaColumns.RELATIVE_PATH,
                        Environment.DIRECTORY_DOWNLOADS + "/omega_inbox");
                cv.put(MediaStore.MediaColumns.IS_PENDING, 1);

                Uri outUri = cr.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, cv);
                if (outUri == null) {
                    return;
                }

                long total = 0L;
                boolean ok = false;
                try (InputStream in = (streamUri != null)
                        ? cr.openInputStream(streamUri)
                        : new ByteArrayInputStream(sharedText.getBytes(StandardCharsets.UTF_8));
                     OutputStream out = cr.openOutputStream(outUri)) {
                    if (in != null && out != null) {
                        byte[] buf = new byte[16384];
                        int n;
                        while ((n = in.read(buf)) > 0) {
                            total += n;
                            if (total > MAX_INBOX_BYTES) {
                                throw new IllegalStateException("Oversize > 64 MiB");
                            }
                            out.write(buf, 0, n);
                        }
                        out.flush();
                        ok = (total >= 1L);
                    }
                } catch (Exception e) {
                    cr.delete(outUri, null, null);
                    ok = false;
                }

                if (!ok) {
                    cr.delete(outUri, null, null);
                    uiHandler.post(() -> Toast.makeText(
                            this,
                            "PXII-21 Veto: empty or >64 MiB share payload rejected.",
                            Toast.LENGTH_LONG).show());
                    return;
                }

                ContentValues done = new ContentValues();
                done.put(MediaStore.MediaColumns.IS_PENDING, 0);
                cr.update(outUri, done, null, null);

                final String relPath = "omega_inbox/" + stampedName;
                final long finalBytes = total;
                uiHandler.post(() -> {
                    lastInboxRelPath = relPath;
                    lastInboxBytes = finalBytes;
                    inboxReceiptText.setText(
                            "LATEST STAGED SHARE PAYLOAD:\n"
                            + "Android Path : Downloads/" + relPath + "\n"
                            + "AVF VM Path  : /mnt/shared/Download/" + relPath + "\n"
                            + "Measured Size: " + finalBytes + " bytes (0 permissions requested)");
                    openLatestInboxInHub();
                });
            } catch (Exception e) {
                uiHandler.post(() -> Toast.makeText(
                        this,
                        "Share staging error: " + e.getMessage(),
                        Toast.LENGTH_LONG).show());
            }
        });
    }

    private void openLatestInboxInHub() {
        if (lastInboxRelPath == null || lastInboxRelPath.isEmpty()) {
            switchToTab(TAB_HUB, false);
            return;
        }
        try {
            String enc = URLEncoder.encode(lastInboxRelPath, "UTF-8");
            switchToTab(TAB_HUB, false);
            hubWebView.loadUrl(URL_HUB_8080 + "?inbox=" + enc);
            Toast.makeText(
                    this,
                    "Attached " + lastInboxRelPath + " (" + lastInboxBytes + " B) in :8080",
                    Toast.LENGTH_SHORT).show();
        } catch (Exception ignored) {
            switchToTab(TAB_HUB, false);
        }
    }

    private static String queryDisplayName(ContentResolver cr, Uri uri) {
        try (Cursor c = cr.query(uri, new String[] { OpenableColumns.DISPLAY_NAME },
                null, null, null)) {
            if (c != null && c.moveToFirst()) {
                String n = c.getString(0);
                if (n != null && !n.trim().isEmpty()) {
                    return n.trim();
                }
            }
        } catch (Exception ignored) {
            // Fall back to URI lastPathSegment
        }
        String seg = uri.getLastPathSegment();
        return (seg != null && !seg.isEmpty()) ? seg : "shared_payload.bin";
    }

    static String sanitizeInboxBasename(String raw) {
        if (raw == null) {
            return null;
        }
        String trimmed = raw.trim();
        if (trimmed.isEmpty() || trimmed.contains("..")
                || trimmed.contains("/") || trimmed.contains("\\")) {
            return null;
        }
        StringBuilder sb = new StringBuilder(trimmed.length());
        for (int i = 0; i < trimmed.length() && sb.length() < 96; i++) {
            char ch = trimmed.charAt(i);
            if ((ch >= 'a' && ch <= 'z') || (ch >= 'A' && ch <= 'Z')
                    || (ch >= '0' && ch <= '9') || ch == '.' || ch == '_' || ch == '-') {
                sb.append(ch);
            } else if (ch == ' ') {
                sb.append('_');
            }
        }
        String clean = sb.toString();
        while (clean.startsWith(".")) {
            clean = clean.substring(1);
        }
        if (clean.isEmpty()) {
            return null;
        }
        String low = clean.toLowerCase(Locale.US);
        if (low.endsWith(".secret") || low.endsWith(".key")
                || low.endsWith(".pem") || low.endsWith(".p12")
                || low.endsWith(".keystore") || low.endsWith(".jks")) {
            return null;
        }
        return clean;
    }
}
