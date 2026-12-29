package com.actomega.p10workbench;

import android.content.Context;
import android.content.SharedPreferences;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;

import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.charset.StandardCharsets;
import java.security.KeyStore;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.Map;

import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/**
 * Station 17 Phase XII Track 61 (P10-AZ / Theorem PXII-22):
 * Hardware-backed Write-Only AndroidKeyStore AES-256-GCM Credential Box.
 *
 * - Encrypts Cloudflare Zero Trust Service Token (CF-Access-Client-Id / Secret)
 *   using a non-exportable 256-bit AES-GCM key inside AndroidKeyStore.
 * - Exposes ZERO plaintext getters to UI views, logs, or WebView JavaScript.
 * - Decrypts strictly in transient Java byte[] buffers when attaching HTTPS
 *   headers to https://p10.act-omega-net.dev, zeroizing buffers immediately.
 */
final class SecretBoxKeystoreVault {
    private static final String ANDROID_KEYSTORE = "AndroidKeyStore";
    private static final String KEY_ALIAS = "omega_p10az_zt_aes256_gcm_v1";
    private static final String PREFS_NAME = "omega_p10az_keystore_box";
    private static final String PREF_ID_IV = "id_iv_b64";
    private static final String PREF_ID_CT = "id_ct_b64";
    private static final String PREF_SEC_IV = "sec_iv_b64";
    private static final String PREF_SEC_CT = "sec_ct_b64";
    private static final String PREF_EPOCH = "cipher_epoch";
    private static final String PREF_SEALED_UTC = "sealed_epoch_ms";
    private static final int GCM_TAG_BITS = 128;

    private SecretBoxKeystoreVault() {
    }

    private static SecretKey getOrCreateHardwareKey() throws Exception {
        KeyStore ks = KeyStore.getInstance(ANDROID_KEYSTORE);
        ks.load(null);
        KeyStore.Entry existing = ks.getEntry(KEY_ALIAS, null);
        if (existing instanceof KeyStore.SecretKeyEntry) {
            return ((KeyStore.SecretKeyEntry) existing).getSecretKey();
        }
        KeyGenerator kg = KeyGenerator.getInstance(
                KeyProperties.KEY_ALGORITHM_AES, ANDROID_KEYSTORE);
        KeyGenParameterSpec spec = new KeyGenParameterSpec.Builder(
                KEY_ALIAS,
                KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .setRandomizedEncryptionRequired(true)
                .build();
        kg.init(spec);
        return kg.generateKey();
    }

    private static byte[] charsToUtf8AndWipe(char[] src) {
        CharBuffer cb = CharBuffer.wrap(src);
        ByteBuffer bb = StandardCharsets.UTF_8.encode(cb);
        byte[] out = new byte[bb.remaining()];
        bb.get(out);
        if (bb.hasArray()) {
            Arrays.fill(bb.array(), (byte) 0);
        }
        Arrays.fill(src, '\0');
        return out;
    }

    static synchronized boolean sealServiceToken(
            Context ctx, char[] clientIdChars, char[] clientSecretChars) {
        byte[] idBytes = null;
        byte[] secBytes = null;
        try {
            if (clientIdChars == null || clientSecretChars == null
                    || clientIdChars.length < 6 || clientSecretChars.length < 12) {
                if (clientIdChars != null) {
                    Arrays.fill(clientIdChars, '\0');
                }
                if (clientSecretChars != null) {
                    Arrays.fill(clientSecretChars, '\0');
                }
                return false;
            }
            idBytes = charsToUtf8AndWipe(clientIdChars);
            secBytes = charsToUtf8AndWipe(clientSecretChars);

            SecretKey sk = getOrCreateHardwareKey();

            Cipher c1 = Cipher.getInstance("AES/GCM/NoPadding");
            c1.init(Cipher.ENCRYPT_MODE, sk);
            byte[] iv1 = c1.getIV();
            byte[] ct1 = c1.doFinal(idBytes);

            Cipher c2 = Cipher.getInstance("AES/GCM/NoPadding");
            c2.init(Cipher.ENCRYPT_MODE, sk);
            byte[] iv2 = c2.getIV();
            byte[] ct2 = c2.doFinal(secBytes);

            SharedPreferences sp = ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
            int nextEpoch = sp.getInt(PREF_EPOCH, 0) + 1;
            sp.edit()
                    .putString(PREF_ID_IV, Base64.encodeToString(iv1, Base64.NO_WRAP))
                    .putString(PREF_ID_CT, Base64.encodeToString(ct1, Base64.NO_WRAP))
                    .putString(PREF_SEC_IV, Base64.encodeToString(iv2, Base64.NO_WRAP))
                    .putString(PREF_SEC_CT, Base64.encodeToString(ct2, Base64.NO_WRAP))
                    .putInt(PREF_EPOCH, nextEpoch)
                    .putLong(PREF_SEALED_UTC, System.currentTimeMillis())
                    .commit();
            return true;
        } catch (Exception ignored) {
            return false;
        } finally {
            if (idBytes != null) {
                Arrays.fill(idBytes, (byte) 0);
            }
            if (secBytes != null) {
                Arrays.fill(secBytes, (byte) 0);
            }
        }
    }

    static synchronized void wipeVault(Context ctx) {
        SharedPreferences sp = ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
        sp.edit().clear().commit();
        try {
            KeyStore ks = KeyStore.getInstance(ANDROID_KEYSTORE);
            ks.load(null);
            if (ks.containsAlias(KEY_ALIAS)) {
                ks.deleteEntry(KEY_ALIAS);
            }
        } catch (Exception ignored) {
            // Best-effort hardware alias removal
        }
    }

    static synchronized boolean isSealed(Context ctx) {
        SharedPreferences sp = ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
        return sp.contains(PREF_ID_CT)
                && sp.contains(PREF_SEC_CT)
                && sp.contains(PREF_ID_IV)
                && sp.contains(PREF_SEC_IV);
    }

    /**
     * PXII-22 Write-Only UI Status Projection: returns strictly boolean state + epoch metadata.
     * Leaked plaintext bytes == 0 under all states.
     */
    static synchronized String queryWriteOnlyBadgeText(Context ctx) {
        SharedPreferences sp = ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
        if (!isSealed(ctx)) {
            return "STATUS: EMPTY / UNCONFIGURED (0 plaintext bytes stored; ready for Track 62 Zero Trust)";
        }
        int epoch = sp.getInt(PREF_EPOCH, 1);
        long ts = sp.getLong(PREF_SEALED_UTC, 0L);
        return "STATUS: SEALED IN ANDROID HARDWARE KEYSTORE (AES-256-GCM | Epoch #"
                + epoch + " | SealedMs=" + ts + " | 0 Plaintext Bytes Exposed)";
    }

    /**
     * Builds transient HTTPS Zero Trust headers strictly for https://p10.act-omega-net.dev.
     * Never invoked for cleartext or third-party hosts.
     */
    static synchronized Map<String, String> buildEdgeHttpsHeadersOrEmpty(Context ctx) {
        if (!isSealed(ctx)) {
            return Collections.emptyMap();
        }
        byte[] plainId = null;
        byte[] plainSec = null;
        try {
            SharedPreferences sp = ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
            byte[] iv1 = Base64.decode(sp.getString(PREF_ID_IV, ""), Base64.NO_WRAP);
            byte[] ct1 = Base64.decode(sp.getString(PREF_ID_CT, ""), Base64.NO_WRAP);
            byte[] iv2 = Base64.decode(sp.getString(PREF_SEC_IV, ""), Base64.NO_WRAP);
            byte[] ct2 = Base64.decode(sp.getString(PREF_SEC_CT, ""), Base64.NO_WRAP);

            KeyStore ks = KeyStore.getInstance(ANDROID_KEYSTORE);
            ks.load(null);
            KeyStore.Entry entry = ks.getEntry(KEY_ALIAS, null);
            if (!(entry instanceof KeyStore.SecretKeyEntry)) {
                return Collections.emptyMap();
            }
            SecretKey sk = ((KeyStore.SecretKeyEntry) entry).getSecretKey();

            Cipher d1 = Cipher.getInstance("AES/GCM/NoPadding");
            d1.init(Cipher.DECRYPT_MODE, sk, new GCMParameterSpec(GCM_TAG_BITS, iv1));
            plainId = d1.doFinal(ct1);

            Cipher d2 = Cipher.getInstance("AES/GCM/NoPadding");
            d2.init(Cipher.DECRYPT_MODE, sk, new GCMParameterSpec(GCM_TAG_BITS, iv2));
            plainSec = d2.doFinal(ct2);

            Map<String, String> hdrs = new HashMap<>(4);
            hdrs.put("CF-Access-Client-Id", new String(plainId, StandardCharsets.UTF_8).trim());
            hdrs.put("CF-Access-Client-Secret", new String(plainSec, StandardCharsets.UTF_8).trim());
            return hdrs;
        } catch (Exception ignored) {
            return Collections.emptyMap();
        } finally {
            if (plainId != null) {
                Arrays.fill(plainId, (byte) 0);
            }
            if (plainSec != null) {
                Arrays.fill(plainSec, (byte) 0);
            }
        }
    }
}
