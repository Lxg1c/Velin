package dev.velin.app;

import android.annotation.TargetApi;
import android.app.Activity;
import android.content.Context;
import android.hardware.biometrics.BiometricManager;
import android.hardware.biometrics.BiometricPrompt;
import android.os.CancellationSignal;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.AtomicFile;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.KeyStore;
import java.util.Arrays;
import java.util.function.Consumer;

import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/** One Cipher and one system prompt per operation. No time-based authorization. */
@TargetApi(30)
final class DeviceKey {
    private static final String STORE = "AndroidKeyStore";
    private static final String ALIAS = "dev.velin.app.device.v1";
    private static final int AUTH = BiometricManager.Authenticators.BIOMETRIC_STRONG
            | BiometricManager.Authenticators.DEVICE_CREDENTIAL;
    private static final int IV_BYTES = 12, TAG_BITS = 128, MATERIAL_BYTES = 32;
    private static final int RECORD_BYTES = IV_BYTES + MATERIAL_BYTES + TAG_BITS / 8;
    private final Cipher cipher;
    private final byte[] record;

    private DeviceKey(Cipher cipher, byte[] record) {
        this.cipher = cipher;
        this.record = record;
    }

    private static AtomicFile storage(Context context) {
        return new AtomicFile(new File(context.getNoBackupFilesDir(), "device.v1"));
    }

    private static KeyStore keyStore() throws GeneralSecurityException, IOException {
        KeyStore store = KeyStore.getInstance(STORE);
        store.load(null);
        return store;
    }

    static boolean available(Context context) {
        BiometricManager manager = context.getSystemService(BiometricManager.class);
        return manager != null && manager.canAuthenticate(AUTH) == BiometricManager.BIOMETRIC_SUCCESS;
    }

    static boolean enabled(Context context) throws GeneralSecurityException, IOException {
        return storage(context).getBaseFile().length() == RECORD_BYTES && keyStore().containsAlias(ALIAS);
    }

    static void disable(Context context) throws GeneralSecurityException, IOException {
        KeyStore store = keyStore();
        if (store.containsAlias(ALIAS)) store.deleteEntry(ALIAS);
        AtomicFile file = storage(context);
        file.delete();
        if (store.containsAlias(ALIAS) || file.getBaseFile().exists()) throw new IOException();
    }

    static DeviceKey prepare(Context context, boolean enroll) throws GeneralSecurityException, IOException {
        if (!available(context) || enabled(context) == enroll) throw new GeneralSecurityException();
        Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
        if (enroll) {
            // A previous interruption or screen-lock reset can leave one half
            // of a registration. Never pair an old record with a replacement key.
            disable(context);
            KeyGenerator generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE);
            generator.init(new KeyGenParameterSpec.Builder(ALIAS,
                    KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                    .setKeySize(256)
                    .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                    .setRandomizedEncryptionRequired(true)
                    .setUserAuthenticationRequired(true)
                    .setUserAuthenticationParameters(0, KeyProperties.AUTH_BIOMETRIC_STRONG
                            | KeyProperties.AUTH_DEVICE_CREDENTIAL)
                    .build());
            cipher.init(Cipher.ENCRYPT_MODE, generator.generateKey());
            return new DeviceKey(cipher, null);
        }
        byte[] record = storage(context).readFully();
        if (record.length != RECORD_BYTES) throw new IOException();
        SecretKey key = (SecretKey) keyStore().getKey(ALIAS, null);
        cipher.init(Cipher.DECRYPT_MODE, key, new GCMParameterSpec(TAG_BITS, record, 0, IV_BYTES));
        return new DeviceKey(cipher, record);
    }

    void authenticate(Activity activity, String address, CancellationSignal cancel, Consumer<Boolean> done) {
        String title = record == null ? "Включить вход через Android"
                : address == null ? "Открыть Velin на телефоне" : "Открыть Velin на компьютере";
        prompt(activity, title, address == null ? null : "Адрес компьютера · " + address, cancel, done);
    }

    void authenticateFill(Activity activity, String recipient, CancellationSignal cancel, Consumer<Boolean> done) {
        prompt(activity, activity.getString(R.string.fill_title), recipient, cancel, done);
    }

    private void prompt(Activity activity, String title, String subtitle, CancellationSignal cancel, Consumer<Boolean> done) {
        BiometricPrompt.Builder builder = new BiometricPrompt.Builder(activity)
                .setTitle(title)
                .setAllowedAuthenticators(AUTH)
                .setConfirmationRequired(true);
        if (subtitle != null) builder.setSubtitle(subtitle);
        builder.build().authenticate(new BiometricPrompt.CryptoObject(cipher), cancel,
                activity.getMainExecutor(), new BiometricPrompt.AuthenticationCallback() {
            @Override public void onAuthenticationSucceeded(BiometricPrompt.AuthenticationResult result) {
                BiometricPrompt.CryptoObject authorized = result.getCryptoObject();
                done.accept(authorized != null && authorized.getCipher() == cipher);
            }

            @Override public void onAuthenticationError(int code, CharSequence error) {
                done.accept(false);
            }
        });
    }

    void wrap(Context context, byte[] material) throws GeneralSecurityException, IOException {
        if (record != null || material == null || material.length != MATERIAL_BYTES) {
            throw new GeneralSecurityException();
        }
        cipher.updateAAD(ALIAS.getBytes(StandardCharsets.US_ASCII));
        byte[] sealed = cipher.doFinal(material);
        byte[] iv = cipher.getIV();
        if (iv.length != IV_BYTES || iv.length + sealed.length != RECORD_BYTES) throw new IOException();
        AtomicFile file = storage(context);
        FileOutputStream out = file.startWrite();
        try {
            out.write(iv);
            out.write(sealed);
            file.finishWrite(out);
        } catch (IOException | RuntimeException failure) {
            file.failWrite(out);
            throw failure;
        }
        if (!enabled(context)) throw new IOException();
    }

    byte[] unwrap() throws GeneralSecurityException {
        if (record == null) throw new GeneralSecurityException();
        cipher.updateAAD(ALIAS.getBytes(StandardCharsets.US_ASCII));
        byte[] material = cipher.doFinal(record, IV_BYTES, record.length - IV_BYTES);
        if (material.length == MATERIAL_BYTES) return material;
        Arrays.fill(material, (byte) 0);
        throw new GeneralSecurityException();
    }
}
