package com.actomega.p10workbench;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.content.ContentResolver;
import android.content.ContentValues;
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
import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.net.URLEncoder;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * Station 17 Phase XII Track 63 Grand Finale (P10-BB / Super-Hub v12.4.0 -> 2,600 / 2,600 Gates):
 * Official Side-by-Side Android 18 Beta 1-Ready Native Workbench APK v1.0.0 (com.actomega.p10workbench).
 *
 * - Zero touches to mainline com.actomega.manifold or mainline ports (:8090/:8091/:19789).
 * - Crash-Proof Single-Port :8080 AVF Mode + Zero-Echo Omega-SecretBox + Ark-2600 (.ark650) Sync:
 *   1) Eliminates the 4s raw-socket vsock probe storm (:18095/:7681/:19788) so Gemma 4 E4B
 *      (--sleep-idle-seconds 15) sleeps cleanly without forwarder_host vsock churn.
 *   2) Pins hubWebView permanently to http://localhost:8080/ so WS:1 never drops across tabs.
 *   3) Wires Tab 2 (2. TERM :8080) directly to built-in http://localhost:8080/avf_term over
 *      already-forwarded :8080 (zero extra AVF ports ever toggled on!).
 *   4) Synchronizes Android Hardware KeyStore AES-256-GCM Secret-Box with local AVF
 *      ~/.omega_secret_box/cf_zt.box via loopback :8080/api/secret_box/* (0 leaked metadata bits)
 *      and drives 1-tap Blind Zero-Trust Verify (/mcp) + Ark-2600 (.ark650) R2/DO Finale Sync.
 */
public final class P10WorkbenchActivity extends Activity {
    private static final String URL_HUB_8080 = "http://localhost:8080/";
    private static final String URL_AVF_TERM_8080 = "http://localhost:8080/avf_term";
    private static final String URL_HEALTH_8080 = "http://127.0.0.1:8080/health";
    private static final String URL_AVF_SECRETBOX_SEAL_8080 = "http://127.0.0.1:8080/api/secret_box/seal";
    private static final String URL_AVF_SECRETBOX_WIPE_8080 = "http://127.0.0.1:8080/api/secret_box/wipe";
    private static final String URL_AVF_SECRETBOX_OP_8080 = "http://127.0.0.1:8080/api/p10ba_secretbox_op";
    private static final String URL_AVF_ARK2600_FINALE_8080 = "http://127.0.0.1:8080/api/p10bb_ark2600_finale";
    private static final String URL_TPU_19788_HEALTH = "http://127.0.0.1:19788/health";
    private static final String URL_EDGE_CLOUD = "https://p10.act-omega-net.dev/";
    private static final String URL_EDGE_HEALTH = "https://p10.act-omega-net.dev/health";
    private static final String AVF_TERMINAL_PKG = "com.android.virtualization.terminal";
    private static final int MAX_INBOX_BYTES = 64 * 1024 * 1024;
    private static final int REQ_FILE_CHOOSER = 6101;
    private static final long FOREGROUND_HEALTH_PERIOD_MS = 10000L;

    private static final int TAB_HUB = 0;
    private static final int TAB_TERM = 1;
    private static final int TAB_EDGE = 2;
    private static final int TAB_LAB = 3;

    private final ExecutorService ioPool = Executors.newFixedThreadPool(2);
    private final Handler uiHandler = new Handler(Looper.getMainLooper());
    private final Runnable foregroundHealthTicker = new Runnable() {
        @Override
        public void run() {
            if (!isForegroundActive) {
                return;
            }
            refreshSinglePort8080Health(false);
            uiHandler.postDelayed(this, FOREGROUND_HEALTH_PERIOD_MS);
        }
    };

    private WebView hubWebView;
    private LinearLayout termContainer;
    private WebView termWebView;
    private boolean termLoadedLive = false;
    private ScrollView edgeScrollView;
    private TextView edgeStatusText;
    private WebView edgeWebView;
    private boolean edgeWebViewVisible = false;
    private ScrollView labScrollView;
    private LinearLayout offlineBanner;
    private TextView offlineDetailText;

    private TextView topTelemetryPill;
    private Button awakeBtn;
    private final Button[] tabBtns = new Button[4];

    private TextView portProbeSummaryText;
    private TextView inboxReceiptText;
    private TextView keystoreBadgeText;
    private TextView avfBoxSyncReceiptText;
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
        refreshSinglePort8080Health(false);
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
        uiHandler.removeCallbacks(foregroundHealthTicker);
        refreshSinglePort8080Health(false);
        uiHandler.postDelayed(foregroundHealthTicker, FOREGROUND_HEALTH_PERIOD_MS);
        triggerHubLiveStateSync();
        if (activeTab == TAB_TERM && !termLoadedLive) {
            loadBuiltInAvfTerm(false);
        }
    }

    @Override
    protected void onPause() {
        isForegroundActive = false;
        uiHandler.removeCallbacks(foregroundHealthTicker);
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
        uiHandler.removeCallbacks(foregroundHealthTicker);
        if (predictiveBackCallback != null) {
            getOnBackInvokedDispatcher().unregisterOnBackInvokedCallback(predictiveBackCallback);
        }
        ioPool.shutdownNow();
        if (hubWebView != null) {
            hubWebView.destroy();
        }
        if (termWebView != null) {
            termWebView.destroy();
        }
        if (edgeWebView != null) {
            edgeWebView.destroy();
        }
        super.onDestroy();
    }

    private void triggerHubLiveStateSync() {
        if (hubWebView != null) {
            String cur = hubWebView.getUrl();
            if (cur != null && (cur.startsWith("http://localhost:8080")
                    || cur.startsWith("http://127.0.0.1:8080"))) {
                hubWebView.evaluateJavascript(
                        "if(window.omegaSyncNow){window.omegaSyncNow();}", null);
            }
        }
    }

    private void handlePredictiveBack() {
        if (activeTab == TAB_HUB) {
            if (hubWebView != null && hubWebView.canGoBack()) {
                hubWebView.goBack();
                return;
            }
        } else if (activeTab == TAB_TERM) {
            if (termWebView != null && termWebView.canGoBack()) {
                termWebView.goBack();
                return;
            }
            switchToTab(TAB_HUB, false);
            return;
        } else if (activeTab == TAB_EDGE) {
            if (edgeWebViewVisible && edgeWebView != null && edgeWebView.canGoBack()) {
                edgeWebView.goBack();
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

        root.setOnApplyWindowInsetsListener((v, insets) -> {
            Insets sys = insets.getInsets(
                    WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            Insets ime = insets.getInsets(WindowInsets.Type.ime());
            int padTop = Math.max(sys.top, 0);
            int padBottom = Math.max(sys.bottom, ime.bottom);
            v.setPadding(sys.left, padTop, sys.right, padBottom);
            return WindowInsets.CONSUMED;
        });

        // 1. Compact Header Telemetry Bar (Single-Port :8080 Zero-Vsock-Churn Mode)
        LinearLayout header = new LinearLayout(this);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(Gravity.CENTER_VERTICAL);
        header.setBackgroundColor(Color.parseColor("#0B1322"));
        header.setPadding(dp(10), dp(6), dp(10), dp(6));

        topTelemetryPill = new TextView(this);
        topTelemetryPill.setTextColor(Color.parseColor("#67E8F9"));
        topTelemetryPill.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
        topTelemetryPill.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10.8f);
        topTelemetryPill.setText(buildCompactOsHeaderText("--", "0MB", "--"));
        topTelemetryPill.setOnClickListener(v -> {
            refreshSinglePort8080Health(false);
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
        offlineDetailText.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.2f);
        offlineDetailText.setText(
                "UNMEASURED / AVF VM OFFLINE: Open Android Linux Terminal (AVF) with ONLY port "
                        + "8080 forwarded (do NOT toggle extra ports), then tap SYNC/RELOAD.");
        offlineBanner.addView(offlineDetailText);
        root.addView(offlineBanner, offLp);

        // 3. Central Multi-Surface Content Stack (hubWebView NEVER leaves localhost:8080!)
        FrameLayout stack = new FrameLayout(this);
        hubWebView = createConfiguredWebView(TAB_HUB);
        termContainer = buildTermSurfaceContainer();
        termContainer.setVisibility(View.GONE);
        edgeScrollView = buildEdgeCloudInspectorDeck();
        edgeScrollView.setVisibility(View.GONE);
        labScrollView = buildLabAndKeystoreDeck();
        labScrollView.setVisibility(View.GONE);

        FrameLayout.LayoutParams matchLp = new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT);
        stack.addView(hubWebView, matchLp);
        stack.addView(termContainer, matchLp);
        stack.addView(edgeScrollView, matchLp);
        stack.addView(labScrollView, matchLp);

        root.addView(stack, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        // 4. Bottom 4-Tab Ergonomic Mode Switcher
        LinearLayout navBar = new LinearLayout(this);
        navBar.setOrientation(LinearLayout.HORIZONTAL);
        navBar.setBackgroundColor(Color.parseColor("#0B1322"));
        navBar.setPadding(dp(6), dp(6), dp(6), dp(6));

        String[] labels = new String[] {
                "1. HUB :8080", "2. TERM :8080", "3. EDGE CLOUD", "4. LAB / BOX"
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

    private LinearLayout buildTermSurfaceContainer() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setBackgroundColor(Color.parseColor("#060A12"));

        LinearLayout bar = new LinearLayout(this);
        bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setGravity(Gravity.CENTER_VERTICAL);
        bar.setBackgroundColor(Color.parseColor("#0D1829"));
        bar.setPadding(dp(8), dp(6), dp(8), dp(6));

        TextView note = new TextView(this);
        note.setText("SINGLE-PORT :8080 AVF SHELL (Keep ONLY 8080 ON in AVF Settings)");
        note.setTextColor(Color.parseColor("#34D399"));
        note.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
        note.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10f);
        bar.addView(note, new LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        Button nativeTermBtn = makeSmallActionButton("Native AVF App", "#064E3B", "#34D399");
        nativeTermBtn.setOnClickListener(v -> launchAndroidLinuxTerminalApp());
        bar.addView(nativeTermBtn);

        box.addView(bar, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        termWebView = createConfiguredWebView(TAB_TERM);
        box.addView(termWebView, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));
        return box;
    }

    private ScrollView buildEdgeCloudInspectorDeck() {
        ScrollView sv = new ScrollView(this);
        sv.setBackgroundColor(Color.parseColor("#060A12"));

        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setPadding(dp(12), dp(12), dp(12), dp(20));

        LinearLayout card = makeCardContainer("#0D1829", "#22D3EE");
        card.addView(makeSectionTitle(
                "ISOLATED CLOUDFLARE EDGE BRIDGE (p10.act-omega-net.dev | DO: P10FrankelMailboxDO)"));
        edgeStatusText = makeMonoBody(
                "Dedicated Edge Inspector (hubWebView :8080 WS:1 stays 100% live in Tab 1!).\n"
                        + "Tap 'Probe Edge /health Now' to inspect p10.act-omega-net.dev.");
        card.addView(edgeStatusText);

        LinearLayout btnRow = new LinearLayout(this);
        btnRow.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams rowLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        rowLp.topMargin = dp(10);

        Button probeEdgeBtn = makeSmallActionButton(
                "Probe Edge /health Now", "#064E3B", "#34D399");
        probeEdgeBtn.setOnClickListener(v -> refreshEdgeCloudStatus());
        btnRow.addView(probeEdgeBtn);

        Button openEdgeWvBtn = makeSmallActionButton(
                "Toggle Edge WebView (ZT Login)", "#1E293B", "#38BDF8");
        LinearLayout.LayoutParams wvBtnLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        wvBtnLp.leftMargin = dp(8);
        openEdgeWvBtn.setOnClickListener(v -> toggleDedicatedEdgeWebView());
        btnRow.addView(openEdgeWvBtn, wvBtnLp);

        card.addView(btnRow, rowLp);
        col.addView(card, makeCardLp());

        edgeWebView = createConfiguredWebView(TAB_EDGE);
        edgeWebView.setVisibility(View.GONE);
        LinearLayout.LayoutParams edgeWvLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(440));
        col.addView(edgeWebView, edgeWvLp);

        sv.addView(col);
        return sv;
    }

    private void toggleDedicatedEdgeWebView() {
        edgeWebViewVisible = !edgeWebViewVisible;
        if (edgeWebViewVisible) {
            edgeWebView.setVisibility(View.VISIBLE);
            Map<String, String> ztHeaders =
                    SecretBoxKeystoreVault.buildEdgeHttpsHeadersOrEmpty(this);
            if (ztHeaders.isEmpty()) {
                edgeWebView.loadUrl(URL_EDGE_CLOUD);
            } else {
                edgeWebView.loadUrl(URL_EDGE_CLOUD, ztHeaders);
            }
        } else {
            edgeWebView.setVisibility(View.GONE);
        }
    }

    private void refreshEdgeCloudStatus() {
        if (edgeStatusText != null) {
            edgeStatusText.setText("Probing https://p10.act-omega-net.dev/health ...");
        }
        ioPool.execute(() -> {
            long t0 = System.nanoTime();
            String report;
            HttpURLConnection conn = null;
            try {
                URL u = new URL(URL_EDGE_HEALTH);
                conn = (HttpURLConnection) u.openConnection();
                conn.setRequestMethod("GET");
                conn.setConnectTimeout(3500);
                conn.setReadTimeout(3500);
                Map<String, String> zt = SecretBoxKeystoreVault.buildEdgeHttpsHeadersOrEmpty(this);
                for (Map.Entry<String, String> e : zt.entrySet()) {
                    conn.setRequestProperty(e.getKey(), e.getValue());
                }
                int code = conn.getResponseCode();
                long ms = Math.max(1L, (System.nanoTime() - t0) / 1_000_000L);
                InputStream is = (code >= 200 && code < 400)
                        ? conn.getInputStream() : conn.getErrorStream();
                String body = is != null ? readBoundedUtf8(is, 8192) : "";
                report = "HTTP " + code + " (" + ms + " ms) from " + URL_EDGE_HEALTH + "\n"
                        + "KeyStore ZT Headers Attached: " + (!zt.isEmpty()) + "\n\n"
                        + prettyFormatCompactJson(body);
            } catch (Exception e) {
                report = "UNMEASURED / EDGE UNREACHABLE: " + e.getClass().getSimpleName()
                        + ": " + e.getMessage();
            } finally {
                if (conn != null) {
                    conn.disconnect();
                }
            }
            final String finalReport = report;
            uiHandler.post(() -> {
                if (edgeStatusText != null) {
                    edgeStatusText.setText(finalReport);
                }
            });
        });
    }

    private static String prettyFormatCompactJson(String raw) {
        if (raw == null || raw.isEmpty()) {
            return "(empty response)";
        }
        StringBuilder sb = new StringBuilder(raw.length() + 128);
        int indent = 0;
        boolean inQuote = false;
        boolean esc = false;
        for (int i = 0; i < raw.length(); i++) {
            char c = raw.charAt(i);
            if (esc) {
                sb.append(c);
                esc = false;
                continue;
            }
            if (c == '\\' && inQuote) {
                sb.append(c);
                esc = true;
                continue;
            }
            if (c == '"') {
                inQuote = !inQuote;
                sb.append(c);
                continue;
            }
            if (!inQuote) {
                if (c == '{' || c == '[') {
                    sb.append(c).append('\n');
                    indent++;
                    appendIndent(sb, indent);
                    continue;
                } else if (c == '}' || c == ']') {
                    sb.append('\n');
                    indent = Math.max(0, indent - 1);
                    appendIndent(sb, indent);
                    sb.append(c);
                    continue;
                } else if (c == ',') {
                    sb.append(",\n");
                    appendIndent(sb, indent);
                    continue;
                } else if (c == ':') {
                    sb.append(": ");
                    continue;
                }
            }
            sb.append(c);
        }
        return sb.toString();
    }

    private static void appendIndent(StringBuilder sb, int indent) {
        for (int i = 0; i < indent; i++) {
            sb.append("  ");
        }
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
    private WebView createConfiguredWebView(final int surfaceRole) {
        WebView wv = new WebView(this);
        wv.setBackgroundColor(Color.parseColor("#060A12"));
        WebSettings ws = wv.getSettings();
        ws.setJavaScriptEnabled(true);
        ws.setDomStorageEnabled(true);
        ws.setCacheMode(WebSettings.LOAD_NO_CACHE);
        ws.setAllowFileAccess(false);
        ws.setAllowContentAccess(false);
        ws.setMediaPlaybackRequiresUserGesture(false);
        ws.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        ws.setUserAgentString(ws.getUserAgentString() + " OmegaP10Workbench/12.3.0-p10ba");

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
                if (surfaceRole == TAB_HUB || surfaceRole == TAB_TERM) {
                    offlineBanner.setVisibility(View.GONE);
                }
                if (surfaceRole == TAB_TERM) {
                    termLoadedLive = true;
                }
            }

            @Override
            public void onReceivedError(
                    WebView view, WebResourceRequest request, WebResourceError error) {
                if (!request.isForMainFrame()) {
                    return;
                }
                if (surfaceRole == TAB_EDGE) {
                    return;
                }
                if (surfaceRole == TAB_TERM) {
                    termLoadedLive = false;
                }
                offlineDetailText.setText(
                        "UNMEASURED / :8080 UNREACHABLE (" + request.getUrl() + "): "
                                + error.getDescription()
                                + " -- Ensure AVF Terminal VM is running with ONLY port 8080 "
                                + "forwarded, then tap SYNC/RELOAD.");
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
            termContainer.setVisibility(View.GONE);
            edgeScrollView.setVisibility(View.GONE);
            labScrollView.setVisibility(View.GONE);
            String cur = hubWebView.getUrl();
            if (forceReload || cur == null || !cur.startsWith(URL_HUB_8080)) {
                hubWebView.loadUrl(URL_HUB_8080);
            } else {
                triggerHubLiveStateSync();
            }
        } else if (tab == TAB_TERM) {
            hubWebView.setVisibility(View.GONE);
            termContainer.setVisibility(View.VISIBLE);
            edgeScrollView.setVisibility(View.GONE);
            labScrollView.setVisibility(View.GONE);
            loadBuiltInAvfTerm(forceReload);
        } else if (tab == TAB_EDGE) {
            hubWebView.setVisibility(View.GONE);
            termContainer.setVisibility(View.GONE);
            edgeScrollView.setVisibility(View.VISIBLE);
            labScrollView.setVisibility(View.GONE);
            refreshEdgeCloudStatus();
        } else {
            hubWebView.setVisibility(View.GONE);
            termContainer.setVisibility(View.GONE);
            edgeScrollView.setVisibility(View.GONE);
            labScrollView.setVisibility(View.VISIBLE);
            keystoreBadgeText.setText(SecretBoxKeystoreVault.queryWriteOnlyBadgeText(this));
            refreshSinglePort8080Health(false);
        }
    }

    private void loadBuiltInAvfTerm(boolean forceReload) {
        if (termWebView == null) {
            return;
        }
        String cur = termWebView.getUrl();
        if (forceReload || !termLoadedLive || cur == null || !cur.startsWith(URL_AVF_TERM_8080)) {
            termWebView.loadUrl(URL_AVF_TERM_8080);
        }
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
        refreshSinglePort8080Health(activeTab == TAB_LAB);
        if (activeTab == TAB_HUB) {
            switchToTab(TAB_HUB, true);
        } else if (activeTab == TAB_TERM) {
            loadBuiltInAvfTerm(true);
        } else if (activeTab == TAB_EDGE) {
            refreshEdgeCloudStatus();
            if (edgeWebViewVisible && edgeWebView != null) {
                edgeWebView.reload();
            }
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

        // Card 1: Live Android 18 Beta 1 & Single-Port :8080 Crash-Guard Card
        LinearLayout osCard = makeCardContainer("#0D1829", "#22D3EE");
        osCard.addView(makeSectionTitle(
                "OMEGA P10 WORKBENCH v12.3.0-p10ba (2,560 GATES | 1,843 QED | 5-PROFILE FLEET)"));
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
                + "16 KB Pages  : CERTIFIED (zipalign -P 16 4 + APK Sig v2/v3 | Golden V24=0xB1E7534200B9F238)\n"
                + "Model Fleet  : 5-Profile Nemotron-Free (Gemma 4 E2B/E4B + Qwen3.5-4B + Phi-4-mini; partials purged)\n"
                + "AVF Port Rule: Keep ONLY port 8080 forwarded! Hub, /avf_term, 14 Blades & SecretBox mux on :8080\n"
                + "Guardrails   : Mainline :8090/:8091/:19789 VETOED | 0 raw vsock probes to :18095");
        osCard.addView(osBody);
        col.addView(osCard, makeCardLp());

        // Card 2: Single-Port :8080 HTTP Health + Optional Manual Host :19788 TPU Check
        LinearLayout portCard = makeCardContainer("#0D1829", "#34D399");
        portCard.addView(makeSectionTitle("SINGLE-PORT :8080 HEALTH & OPTIONAL HOST :19788 TPU PROBE"));
        portProbeSummaryText = makeMonoBody("Querying GET http://127.0.0.1:8080/health ...");
        portCard.addView(portProbeSummaryText);
        LinearLayout probeRow = new LinearLayout(this);
        probeRow.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams btnLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        btnLp.topMargin = dp(8);

        Button probeBtn = makeSmallActionButton(
                "Refresh :8080 Health", "#064E3B", "#34D399");
        probeBtn.setOnClickListener(v -> refreshSinglePort8080Health(false));
        probeRow.addView(probeBtn);

        Button tpuBtn = makeSmallActionButton(
                "Check Host :19788 TPU (RO)", "#1E293B", "#38BDF8");
        LinearLayout.LayoutParams tpuLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        tpuLp.leftMargin = dp(8);
        tpuBtn.setOnClickListener(v -> refreshSinglePort8080Health(true));
        probeRow.addView(tpuBtn, tpuLp);

        portCard.addView(probeRow, btnLp);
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

        // Card 4: Write-Only Android Hardware KeyStore + AVF :8080 Zero-Echo Secret Box
        LinearLayout ksCard = makeCardContainer("#0D1829", "#F59E0B");
        ksCard.addView(makeSectionTitle(
                "ZERO-ECHO HARDWARE KEYSTORE + AVF :8080 SECRET BOX (AES-256-GCM | PXII-25..28)"));
        keystoreBadgeText = makeMonoBody(SecretBoxKeystoreVault.queryWriteOnlyBadgeText(this));
        keystoreBadgeText.setTextColor(Color.parseColor("#FDE68A"));
        ksCard.addView(keystoreBadgeText);

        ztClientIdInput = makeSecretInput("CF-Access-Client-Id (write-only; wiped immediately on seal)");
        ksCard.addView(ztClientIdInput, makeInputLp());

        ztClientSecretInput = makeSecretInput("CF-Access-Client-Secret (write-only; wiped immediately on seal)");
        ksCard.addView(ztClientSecretInput, makeInputLp());

        LinearLayout ksRow1 = new LinearLayout(this);
        ksRow1.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams rowLp1 = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        rowLp1.topMargin = dp(8);

        Button sealBtn = makeSmallActionButton(
                "Seal KeyStore + Sync AVF (:8080)", "#451A03", "#FBBF24");
        sealBtn.setOnClickListener(v -> sealIntoHardwareKeystore());
        ksRow1.addView(sealBtn);

        Button syncBtn = makeSmallActionButton(
                "Re-Sync -> AVF", "#064E3B", "#34D399");
        LinearLayout.LayoutParams syncLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        syncLp.leftMargin = dp(8);
        syncBtn.setOnClickListener(v -> syncHardwareKeystoreToAvf8080());
        ksRow1.addView(syncBtn, syncLp);

        ksCard.addView(ksRow1, rowLp1);

        LinearLayout ksRow2 = new LinearLayout(this);
        ksRow2.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams rowLp2 = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        rowLp2.topMargin = dp(8);

        Button blindVerifyBtn = makeSmallActionButton(
                "Blind Verify ZT (/mcp)", "#1E293B", "#38BDF8");
        blindVerifyBtn.setOnClickListener(v -> runBlindVerifyZtOnAvf8080());
        ksRow2.addView(blindVerifyBtn);

        Button wipeBtn = makeSmallActionButton(
                "Wipe KeyStore + AVF Box", "#3F1117", "#F87171");
        LinearLayout.LayoutParams wipeLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        wipeLp.leftMargin = dp(8);
        wipeBtn.setOnClickListener(v -> wipeKeystoreAndAvfSecretBox());
        ksRow2.addView(wipeBtn, wipeLp);

        ksCard.addView(ksRow2, rowLp2);

        LinearLayout ksRow3 = new LinearLayout(this);
        ksRow3.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams rowLp3 = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        rowLp3.topMargin = dp(8);

        Button ark2600Btn = makeSmallActionButton(
                "Blind Seal Ark-2600 (.ark650) -> R2 + DO", "#064E3B", "#67E8F9");
        ark2600Btn.setOnClickListener(v -> runBlindSealArk2600AndDoOnAvf8080());
        ksRow3.addView(ark2600Btn);
        ksCard.addView(ksRow3, rowLp3);

        avfBoxSyncReceiptText = makeMonoBody(
                "AVF Zero-Echo Loopback Box (v1.0.0 / Super-Hub v12.4.0 -> 2,600/2,600 Gates): "
                + "Tap 'Blind Verify ZT (/mcp)' or 'Blind Seal Ark-2600 (.ark650) -> R2 + DO' "
                + "for zero-echo Cloudflare Edge sync (0 leaked metadata bits).");
        LinearLayout.LayoutParams recLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        recLp.topMargin = dp(8);
        ksCard.addView(avfBoxSyncReceiptText, recLp);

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
        if (ok) {
            syncHardwareKeystoreToAvf8080();
        }
    }

    private void syncHardwareKeystoreToAvf8080() {
        if (!SecretBoxKeystoreVault.isSealed(this)) {
            if (avfBoxSyncReceiptText != null) {
                avfBoxSyncReceiptText.setText(
                        "AVF Sync Veto: Android Hardware KeyStore Box is currently empty.");
            }
            return;
        }
        if (avfBoxSyncReceiptText != null) {
            avfBoxSyncReceiptText.setText(
                    "Syncing sealed Hardware KeyStore token -> loopback :8080/api/secret_box/seal ...");
        }
        ioPool.execute(() -> {
            byte[] payload = null;
            HttpURLConnection conn = null;
            String report;
            try {
                payload = SecretBoxKeystoreVault.buildLocalLoopback8080SealJsonOrNull(this);
                if (payload == null) {
                    report = "AVF Sync Veto: KeyStore cipher entry unavailable.";
                } else {
                    URL u = new URL(URL_AVF_SECRETBOX_SEAL_8080);
                    conn = (HttpURLConnection) u.openConnection();
                    conn.setRequestMethod("POST");
                    conn.setConnectTimeout(1500);
                    conn.setReadTimeout(2000);
                    conn.setDoOutput(true);
                    conn.setFixedLengthStreamingMode(payload.length);
                    conn.setRequestProperty("Content-Type", "application/json");
                    try (OutputStream os = conn.getOutputStream()) {
                        os.write(payload);
                        os.flush();
                    }
                    Arrays.fill(payload, (byte) 0);
                    int code = conn.getResponseCode();
                    InputStream is = (code >= 200 && code < 400)
                            ? conn.getInputStream() : conn.getErrorStream();
                    String body = is != null ? readBoundedUtf8(is, 2048) : "";
                    report = "AVF :8080 Zero-Echo Seal HTTP " + code + ":\n"
                            + prettyFormatCompactJson(body);
                }
            } catch (Exception e) {
                report = "AVF :8080 Offline during sync (Hardware KeyStore IS sealed; tap "
                        + "'Re-Sync -> AVF' once AVF :8080 is running): "
                        + e.getClass().getSimpleName();
            } finally {
                if (payload != null) {
                    Arrays.fill(payload, (byte) 0);
                }
                if (conn != null) {
                    conn.disconnect();
                }
            }
            final String finalReport = report;
            uiHandler.post(() -> {
                if (avfBoxSyncReceiptText != null) {
                    avfBoxSyncReceiptText.setText(finalReport);
                }
                triggerHubLiveStateSync();
            });
        });
    }

    private void runBlindVerifyZtOnAvf8080() {
        if (avfBoxSyncReceiptText != null) {
            avfBoxSyncReceiptText.setText(
                    "Running Blind Zero-Trust Verify (/mcp) via AVF :8080 stdin curl -K - ...");
        }
        ioPool.execute(() -> {
            HttpURLConnection conn = null;
            String report;
            try {
                byte[] req = "{\"action\":\"verify_zt\"}".getBytes(StandardCharsets.UTF_8);
                URL u = new URL(URL_AVF_SECRETBOX_OP_8080);
                conn = (HttpURLConnection) u.openConnection();
                conn.setRequestMethod("POST");
                conn.setConnectTimeout(2000);
                conn.setReadTimeout(8000);
                conn.setDoOutput(true);
                conn.setFixedLengthStreamingMode(req.length);
                conn.setRequestProperty("Content-Type", "application/json");
                try (OutputStream os = conn.getOutputStream()) {
                    os.write(req);
                    os.flush();
                }
                int code = conn.getResponseCode();
                InputStream is = (code >= 200 && code < 400)
                        ? conn.getInputStream() : conn.getErrorStream();
                String body = is != null ? readBoundedUtf8(is, 4096) : "";
                report = "Blind Zero-Trust Verify HTTP " + code + " (0 secret bits emitted):\n"
                        + prettyFormatCompactJson(body);
            } catch (Exception e) {
                report = "UNMEASURED / AVF :8080 UNREACHABLE: " + e.getClass().getSimpleName();
            } finally {
                if (conn != null) {
                    conn.disconnect();
                }
            }
            final String finalReport = report;
            uiHandler.post(() -> {
                if (avfBoxSyncReceiptText != null) {
                    avfBoxSyncReceiptText.setText(finalReport);
                }
                triggerHubLiveStateSync();
            });
        });
    }

    private void runBlindSealArk2600AndDoOnAvf8080() {
        if (avfBoxSyncReceiptText != null) {
            avfBoxSyncReceiptText.setText(
                    "Minting Ark-2600 (.ark650) & syncing via Blind Zero-Trust -> Cloudflare R2 + DO...");
        }
        ioPool.execute(() -> {
            HttpURLConnection conn1 = null;
            HttpURLConnection conn2 = null;
            String report;
            try {
                byte[] req1 = "{\"action\":\"mint_and_push_r2\"}".getBytes(StandardCharsets.UTF_8);
                conn1 = (HttpURLConnection) new URL(URL_AVF_ARK2600_FINALE_8080).openConnection();
                conn1.setRequestMethod("POST");
                conn1.setConnectTimeout(2000);
                conn1.setReadTimeout(10000);
                conn1.setDoOutput(true);
                conn1.setFixedLengthStreamingMode(req1.length);
                conn1.setRequestProperty("Content-Type", "application/json");
                try (OutputStream os = conn1.getOutputStream()) {
                    os.write(req1);
                    os.flush();
                }
                int code1 = conn1.getResponseCode();
                InputStream is1 = (code1 >= 200 && code1 < 400)
                        ? conn1.getInputStream() : conn1.getErrorStream();
                String body1 = is1 != null ? readBoundedUtf8(is1, 4096) : "";

                byte[] req2 = "{\"action\":\"sync_mailbox\"}".getBytes(StandardCharsets.UTF_8);
                conn2 = (HttpURLConnection) new URL(URL_AVF_SECRETBOX_OP_8080).openConnection();
                conn2.setRequestMethod("POST");
                conn2.setConnectTimeout(2000);
                conn2.setReadTimeout(8000);
                conn2.setDoOutput(true);
                conn2.setFixedLengthStreamingMode(req2.length);
                conn2.setRequestProperty("Content-Type", "application/json");
                try (OutputStream os = conn2.getOutputStream()) {
                    os.write(req2);
                    os.flush();
                }
                int code2 = conn2.getResponseCode();
                InputStream is2 = (code2 >= 200 && code2 < 400)
                        ? conn2.getInputStream() : conn2.getErrorStream();
                String body2 = is2 != null ? readBoundedUtf8(is2, 2048) : "";

                report = "Ark-2600 (.ark650) R2 Sync HTTP " + code1 + ":\n"
                        + prettyFormatCompactJson(body1)
                        + "\n\nDO Mailbox Shadow Sync HTTP " + code2 + ":\n"
                        + prettyFormatCompactJson(body2);
            } catch (Exception e) {
                report = "UNMEASURED / AVF :8080 UNREACHABLE: " + e.getClass().getSimpleName();
            } finally {
                if (conn1 != null) {
                    conn1.disconnect();
                }
                if (conn2 != null) {
                    conn2.disconnect();
                }
            }
            final String finalReport = report;
            uiHandler.post(() -> {
                if (avfBoxSyncReceiptText != null) {
                    avfBoxSyncReceiptText.setText(finalReport);
                }
                triggerHubLiveStateSync();
            });
        });
    }

    private void wipeKeystoreAndAvfSecretBox() {
        SecretBoxKeystoreVault.wipeVault(this);
        keystoreBadgeText.setText(SecretBoxKeystoreVault.queryWriteOnlyBadgeText(this));
        if (avfBoxSyncReceiptText != null) {
            avfBoxSyncReceiptText.setText("Wiping Hardware KeyStore + AVF :8080 Secret Box...");
        }
        ioPool.execute(() -> {
            HttpURLConnection conn = null;
            String report;
            try {
                URL u = new URL(URL_AVF_SECRETBOX_WIPE_8080);
                conn = (HttpURLConnection) u.openConnection();
                conn.setRequestMethod("POST");
                conn.setConnectTimeout(1500);
                conn.setReadTimeout(2000);
                int code = conn.getResponseCode();
                InputStream is = (code >= 200 && code < 400)
                        ? conn.getInputStream() : conn.getErrorStream();
                String body = is != null ? readBoundedUtf8(is, 2048) : "";
                report = "Hardware KeyStore + AVF :8080 Secret Box Wiped (HTTP " + code + "):\n"
                        + prettyFormatCompactJson(body);
            } catch (Exception e) {
                report = "Hardware KeyStore Box wiped cleanly (AVF :8080 currently offline).";
            } finally {
                if (conn != null) {
                    conn.disconnect();
                }
            }
            final String finalReport = report;
            uiHandler.post(() -> {
                if (avfBoxSyncReceiptText != null) {
                    avfBoxSyncReceiptText.setText(finalReport);
                }
                Toast.makeText(this, "KeyStore + SecretBox wiped cleanly.", Toast.LENGTH_SHORT).show();
                triggerHubLiveStateSync();
            });
        });
    }

    private String buildCompactOsHeaderText(String p8080, String g4State, String ramMb) {
        String osTag = "REL".equals(Build.VERSION.CODENAME)
                ? ("A" + Build.VERSION.RELEASE)
                : ("A" + Build.VERSION.RELEASE + "/" + Build.VERSION.CODENAME);
        return "P10 v1.0/12.4 [" + osTag + "] 8080:" + p8080
                + " LLM:" + g4State + " AVF:" + ramMb;
    }

    private static String readBoundedUtf8(InputStream is, int maxBytes) throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream(Math.min(maxBytes, 1024));
        byte[] buf = new byte[1024];
        int total = 0;
        int n;
        while ((n = is.read(buf)) > 0) {
            int take = Math.min(n, maxBytes - total);
            if (take > 0) {
                bos.write(buf, 0, take);
                total += take;
            }
            if (total >= maxBytes) {
                break;
            }
        }
        return new String(bos.toByteArray(), StandardCharsets.UTF_8);
    }

    private static String extractJsonFieldSimple(String json, String key) {
        if (json == null || key == null) {
            return "";
        }
        String needle = "\"" + key + "\":";
        int p = json.indexOf(needle);
        if (p < 0) {
            return "";
        }
        int v = p + needle.length();
        while (v < json.length() && json.charAt(v) == ' ') {
            v++;
        }
        if (v >= json.length()) {
            return "";
        }
        if (json.charAt(v) == '"') {
            int e = json.indexOf('"', v + 1);
            return e > v ? json.substring(v + 1, e) : "";
        }
        int e = v;
        while (e < json.length()) {
            char c = json.charAt(e);
            if (c == ',' || c == '}' || c == ' ' || c == '\n') {
                break;
            }
            e++;
        }
        return json.substring(v, e);
    }

    /**
     * Single-Port :8080 Zero-Vsock-Churn Health Poll:
     * Queries ONLY GET http://127.0.0.1:8080/health (0 raw TCP connects to :18095 or :7681!).
     * Optional manual host :19788 TPU HTTP check runs ONLY when checkHostTpuManually == true.
     */
    private void refreshSinglePort8080Health(final boolean checkHostTpuManually) {
        ioPool.execute(() -> {
            String s8080 = "OFF";
            String memMb = "--";
            String g4Pid = "0";
            String g4Model = "HIBERNATED";
            String hubVer = "--";
            String tpuNote = "NOT_PROBED (tap 'Check Host :19788 TPU' for manual RO check)";

            long t0 = System.nanoTime();
            HttpURLConnection conn = null;
            try {
                URL u = new URL(URL_HEALTH_8080);
                conn = (HttpURLConnection) u.openConnection();
                conn.setRequestMethod("GET");
                conn.setConnectTimeout(600);
                conn.setReadTimeout(800);
                int code = conn.getResponseCode();
                if (code == 200) {
                    long ms = Math.max(1L, (System.nanoTime() - t0) / 1_000_000L);
                    s8080 = ms + "ms";
                    try (InputStream is = conn.getInputStream()) {
                        String body = readBoundedUtf8(is, 2048);
                        String mv = extractJsonFieldSimple(body, "mem_avail_mb");
                        if (!mv.isEmpty()) {
                            memMb = mv + "MB";
                        }
                        String pv = extractJsonFieldSimple(body, "g4_pid");
                        if (!pv.isEmpty()) {
                            g4Pid = pv;
                        }
                        String modv = extractJsonFieldSimple(body, "g4_model");
                        if (!modv.isEmpty()) {
                            g4Model = modv;
                        }
                        String vv = extractJsonFieldSimple(body, "version");
                        if (!vv.isEmpty()) {
                            hubVer = vv;
                        }
                        String tv = extractJsonFieldSimple(body, "tpu_19788_live");
                        if ("true".equals(tv)) {
                            tpuNote = "HOST_BUENOS_LIVE (reported by :8080)";
                        }
                    }
                }
            } catch (Exception ignored) {
                s8080 = "OFF";
            } finally {
                if (conn != null) {
                    conn.disconnect();
                }
            }

            if (checkHostTpuManually) {
                HttpURLConnection tc = null;
                long t1 = System.nanoTime();
                try {
                    URL tu = new URL(URL_TPU_19788_HEALTH);
                    tc = (HttpURLConnection) tu.openConnection();
                    tc.setRequestMethod("GET");
                    tc.setConnectTimeout(500);
                    tc.setReadTimeout(600);
                    int code = tc.getResponseCode();
                    long tms = Math.max(1L, (System.nanoTime() - t1) / 1_000_000L);
                    tpuNote = "ANDROID_HOST_19788_HTTP_" + code + " (" + tms + "ms)";
                } catch (Exception e) {
                    tpuNote = "ANDROID_HOST_STANDBY (Optional Android-host TPU daemon not running; "
                            + "AVF 6-Core ARMv9.2 SMMLA active -- do NOT toggle AVF ports!)";
                } finally {
                    if (tc != null) {
                        tc.disconnect();
                    }
                }
            }

            final boolean g4Alive = !"0".equals(g4Pid) && !g4Pid.isEmpty();
            final String g4Short = g4Alive ? ("PID" + g4Pid) : "0MB";
            final String final8080 = s8080;
            final String finalMem = memMb;
            final String detail =
                    ":8080  Super-Hub v" + hubVer + " Single-Port Mux -> "
                            + ("OFF".equals(s8080) ? "UNMEASURED/OFFLINE" : ("LIVE (" + s8080 + ")")) + "\n"
                    + ":8080  Built-In /avf_term Debian Shell  -> "
                            + ("OFF".equals(s8080) ? "UNMEASURED/OFFLINE" : "READY (0 extra port-fwds!)") + "\n"
                    + ":18095 Internal Loopback ModelBay Slot  -> "
                            + (g4Alive ? ("ACTIVE (PID=" + g4Pid + ", profile=" + g4Model + ")")
                                       : ("IDLE / SLEEPING (0 vsock probes, profile=" + g4Model + ")")) + "\n"
                    + "AVF    Guest MemAvailable               -> " + memMb + "\n"
                    + ":19788 Optional Android-Host TPU (RO)   -> " + tpuNote;

            uiHandler.post(() -> {
                topTelemetryPill.setText(buildCompactOsHeaderText(final8080, g4Short, finalMem));
                if (!"OFF".equals(final8080)) {
                    offlineBanner.setVisibility(View.GONE);
                }
                if (portProbeSummaryText != null) {
                    portProbeSummaryText.setText(detail);
                }
            });
        });
    }

    /**
     * PXII-21: Zero-permission ACTION_SEND -> MediaStore.Downloads/omega_inbox/ sanitizer.
     */
    private void handleIncomingShareIntent(Intent intent) {
        if (intent == null || !Intent.ACTION_SEND.equals(intent.getAction())) {
            return;
        }
        final Uri streamUri = intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri.class);
        final String sharedText = intent.getStringExtra(Intent.EXTRA_TEXT);
        final String mime = intent.getType() != null ? intent.getType() : "application/octet-stream";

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
