package photo.firstproof.camera.core.share

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Test
import photo.firstproof.camera.core.capture.DefaultEditSettings
import uniffi.firstproof_engine.EmulsionArchetype
import uniffi.firstproof_engine.PrintMediaMode

class ProofShareServiceTest {

    @Test
    fun testEditsCacheSignatureInvalidatesOnAnyDevelopChange() {
        val base = DefaultEditSettings.create()
        val baseSig = ProofShareService.editsCacheSignature(base)

        assertEquals(baseSig, ProofShareService.editsCacheSignature(DefaultEditSettings.create()))
        assertNotEquals(baseSig, ProofShareService.editsCacheSignature(base.copy(exposure = 0.75f)))
        assertNotEquals(baseSig, ProofShareService.editsCacheSignature(base.copy(contrast = 15.0f)))
        assertNotEquals(baseSig, ProofShareService.editsCacheSignature(base.copy(emulsionArchetype = EmulsionArchetype.ROCHESTER_PORTRAIT400)))
        assertNotEquals(baseSig, ProofShareService.editsCacheSignature(base.copy(printMedia = PrintMediaMode.entries.first { it != PrintMediaMode.NONE })))
        assertNotEquals(baseSig, ProofShareService.editsCacheSignature(base.copy(rotation = 90)))
        assertNotEquals(baseSig, ProofShareService.editsCacheSignature(base.copy(temperature = 4200.0f)))
    }
}
