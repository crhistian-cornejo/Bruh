package pe.corx.bruh

import org.junit.Assert.*
import org.junit.Test
import pe.corx.bruh.link.Room
import pe.corx.bruh.link.RoomTheme
import pe.corx.bruh.link.Tone
import pe.corx.bruh.link.Words
import pe.corx.bruh.scenery.Backdrop
import pe.corx.bruh.scenery.Cat
import pe.corx.bruh.scenery.Engraving
import pe.corx.bruh.scenery.Sky
import pe.corx.bruh.ui.ThemeMode
import pe.corx.bruh.ui.resolveInks

class SceneryTest {
    @Test fun backdropAndThemeModeKeysRoundTrip() {
        for (kind in Backdrop.entries) assertEquals(kind, Backdrop.fromKey(kind.key))
        assertEquals(Backdrop.AURORA, Backdrop.fromKey(null))
        assertEquals(Backdrop.AURORA, Backdrop.fromKey("unknown"))

        for (mode in ThemeMode.entries) assertEquals(mode, ThemeMode.fromKey(mode.key))
        assertEquals(ThemeMode.SYSTEM, ThemeMode.fromKey(null))
        assertEquals(ThemeMode.SYSTEM, ThemeMode.fromKey("unknown"))
    }

    @Test fun roomThemeDeserializesAndTintsInks() {
        val raw = """{"name":"Mac","theme":{"light":{"accent":111111,"ground":16447980},"dark":{"accent":11110994,"ground":2564377}}}"""
        val room = Words.decodeFromString(Room.serializer(), raw)
        assertNotNull(room.theme)
        assertEquals(0xA98A52L, room.theme?.dark?.accent)
        assertEquals(0x272119L, room.theme?.dark?.ground)

        val plainLight = resolveInks(night = false, computerTheme = null)
        val tintedLight = resolveInks(night = false, computerTheme = room.theme)
        assertNotEquals(plainLight.paper, tintedLight.paper)
        assertNotEquals(plainLight.outgoing, tintedLight.outgoing)

        val oldRoom = Words.decodeFromString(Room.serializer(), """{"name":"Old"}""")
        assertNull(oldRoom.theme)
    }

    @Test fun engravingRendersRidgesPinesAndGrassInBothInks() {
        val day = Engraving(width = 160, height = 260, foot = 210, moonTop = 48, dark = false)
        val night = day.copy(dark = true)
        val dayPx = day.renderPixels()
        val nightPx = night.renderPixels()
        assertEquals(160 * 260, dayPx.size)
        val dayLit = dayPx.count { (it ushr 24) > 0 }
        val nightLit = nightPx.count { (it ushr 24) > 0 }
        assertTrue("Expected stippled dots in day engraving, got $dayLit", dayLit > 400)
        assertTrue("Expected stippled dots in night engraving, got $nightLit", nightLit > 400)
        // Day uses black ink (RGB = 0), night uses white ink (RGB = 0xFFFFFF).
        assertTrue(dayPx.filter { (it ushr 24) > 0 }.all { (it and 0x00FFFFFF) == 0 })
        assertTrue(nightPx.filter { (it ushr 24) > 0 }.all { (it and 0x00FFFFFF) == 0x00FFFFFF })
        // Skyline sits above the foot line across the viewport.
        assertTrue(day.skyline(80.0) < day.foot.toDouble())
    }

    @Test fun orbCloudAndCatRenderNonEmptyBitmaps() {
        val sun = Engraving.orbPixels(night = false, dark = false)
        val moon = Engraving.orbPixels(night = true, dark = true)
        val cloud = Engraving.puffPixels(41, dark = false)
        val walkCat = Cat.pixels(Cat.Pose.Walking(3), left = false, dark = false)
        val sitCat = Cat.pixels(Cat.Pose.Sitting(0), left = true, dark = true)

        assertTrue(sun.count { (it ushr 24) > 0 } > 500)
        assertTrue(moon.count { (it ushr 24) > 0 } > 500)
        assertTrue(cloud.count { (it ushr 24) > 0 } > 200)
        assertTrue(walkCat.count { (it ushr 24) > 0 } > 200)
        assertTrue(sitCat.count { (it ushr 24) > 0 } > 200)
        assertTrue(Cat.rest(0.0) in 0..3)
    }

    @Test fun skyCloudWrapsAndShowerCycles() {
        val spec = Sky.clouds.first()
        val x0 = Sky.cloud(spec, time = 0.0, wide = 400.0)
        val x1 = Sky.cloud(spec, time = 10.0, wide = 400.0)
        assertTrue(x1 > x0)
        // Peak of a shower cycle happens ~12 s after a 46 s boundary.
        val peak = Sky.pouring(12.0)
        assertTrue("Expected rain during shower peak, got ${peak.strong}", peak.strong > 0.8)
        val dry = Sky.pouring(40.0)
        assertEquals(0.0, dry.strong, 1e-6)
        assertTrue(Sky.path(night = false, gone = 0.0).level > 0.99)
        assertEquals(0.0, Sky.path(night = false, gone = 1.0).level, 1e-6)
    }

    @Test fun engravingDepthPartsAndCrestsPartitionScene() {
        val full = Engraving(width = 180, height = 420, foot = 380, moonTop = 48, dark = false)
        for (part in Engraving.Part.entries) {
            val slice = full.copy(part = part)
            val crest = slice.crest(step = 6.0)
            assertTrue("Expected crest points for $part", crest.size > 10)
            assertTrue("Crest for $part should stay above foot", crest.all { it.second <= full.foot.toDouble() })
            val lit = slice.renderPixels().count { (it ushr 24) > 0 }
            assertTrue("Expected engraved dots for $part, got $lit", lit > 100)
        }
    }
}
