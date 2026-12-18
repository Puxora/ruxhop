package app.ruxhop.android.core

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

internal class InstallIdentity(context: Context) {
    private val storage = context.getSharedPreferences("device_identity", Context.MODE_PRIVATE)

    @Synchronized
    fun readOrCreate(): ByteArray {
        val keyStore = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        val stored = storage.getString("wrapped_seed", null)
        val existing = keyStore.getKey(KEY_ALIAS, null) as? SecretKey
        if (stored != null) {
            val key = existing ?: throw RuxHopFailure("identityFailed")
            val packed = Base64.decode(stored, Base64.NO_WRAP)
            return Cipher.getInstance(TRANSFORMATION).run {
                init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, packed.copyOfRange(0, IV_SIZE)))
                doFinal(packed.copyOfRange(IV_SIZE, packed.size)).also {
                    if (it.size != SEED_SIZE) throw RuxHopFailure("identityFailed")
                }
            }
        }

        val key = existing ?: KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").run {
            init(
                KeyGenParameterSpec.Builder(
                    KEY_ALIAS,
                    KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
                )
                    .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                    .setKeySize(256)
                    .build(),
            )
            generateKey()
        }
        val seed = ByteArray(SEED_SIZE).also(SecureRandom()::nextBytes)
        try {
            val packed = Cipher.getInstance(TRANSFORMATION).run {
                init(Cipher.ENCRYPT_MODE, key)
                if (iv.size != IV_SIZE) throw RuxHopFailure("identityFailed")
                iv + doFinal(seed)
            }
            val saved = storage.edit().putString("wrapped_seed", Base64.encodeToString(packed, Base64.NO_WRAP)).commit()
            if (!saved) throw RuxHopFailure("identityFailed")
            return seed
        } catch (failure: Exception) {
            seed.fill(0)
            throw failure
        }
    }

    private companion object {
        const val KEY_ALIAS = "ruxhop.device.seed"
        const val TRANSFORMATION = "AES/GCM/NoPadding"
        const val IV_SIZE = 12
        const val SEED_SIZE = 32
    }
}
