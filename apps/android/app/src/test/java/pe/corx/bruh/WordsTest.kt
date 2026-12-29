package pe.corx.bruh

import java.io.File
import javax.xml.parsers.DocumentBuilderFactory
import org.junit.Assert.*
import org.junit.Test
import org.w3c.dom.Element

/** The three languages say the same things, and no Spanish stays written in the code. Gradle runs it inside `app/`. */
class WordsTest {
    private val folders = listOf("values", "values-es", "values-b+zh+Hans")
    private val holder = Regex("%(\\d+\\$)?[-.\\d]*[a-zA-Z%]")

    /** Every name with its placeholders; in a plural, those of «other», which every language has. */
    private fun read(folder: String): Map<String, List<String>> {
        val all = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(File("src/main/res/$folder/strings.xml")).documentElement.childNodes
        return (0 until all.length).mapNotNull { all.item(it) as? Element }.filter { it.getAttribute("translatable") != "false" }.associate { one ->
            val items = one.getElementsByTagName("item")
            val text = if (items.length == 0) one.textContent else (0 until items.length).map { items.item(it) as Element }.single { it.getAttribute("quantity") == "other" }.textContent
            "${one.tagName} ${one.getAttribute("name")}" to holder.findAll(text).map { it.value }.sorted().toList()
        }
    }

    @Test fun everyTextIsInTheThreeLanguages() {
        val english = read("values")
        folders.drop(1).forEach { folder ->
            val other = read(folder)
            assertEquals("Names of $folder", english.keys.sorted(), other.keys.sorted())
            english.forEach { (name, holders) -> assertEquals("Placeholders of $name in $folder", holders, other[name]) }
        }
    }

    /** Spanish words that are read by the code, not by the user: kinds of chart the model may write. */
    private val read = setOf("línea", "área", "barras", "dispersión", "tormenta eléctrica")
    private val letters = Regex("[áéíóúüñÁÉÍÓÚÑ¿¡«»]")
    private val common = Regex("(?i)(^|\\s)(el|la|los|las|un|una|de|del|en|que|con|sin|por|para|tu|te|se|no|ya|hay|otra?|más)(\\s|$|[.,…])")
    /** A text given straight to what is shown or spoken. */
    private val shown = Regex("(\\bText|\\bPill|\\bHeading|\\bSection|\\bField|\\bEmpty|\\bRound|\\bAction|\\bQuiet|\\bsay|contentDescription =|stateDescription =|onClickLabel =|onLongClickLabel =|notice =|problem =)[^\"\\n]{0,60}\"((?:[^\"\\\\\\n]|\\\\.)*)\"")
    /** Comments go, strings stay: one pass, so that a `//` inside an address is not taken for a comment. */
    private val token = Regex("\"\"\"[\\s\\S]*?\"\"\"|\"(?:[^\"\\\\\\n]|\\\\.)*\"|'(?:[^'\\\\\\n]|\\\\.)*'|//[^\\n]*|/\\*[\\s\\S]*?\\*/")
    private val template = Regex("\\$\\{[^}]*}|\\$\\w+")

    @Test fun nothingIsWrittenInSpanishInTheCode() {
        val found = mutableListOf<String>()
        File("src/main/java").walk().filter { it.extension == "kt" }.forEach { file ->
            val code = token.replace(file.readText()) { if (it.value.startsWith("/")) " " else it.value }
            token.findAll(code).map { it.value }.filter { it.startsWith("\"") }.map { it.trim('"') }.filter { it !in read }.forEach {
                val words = template.replace(it, "")
                if (letters.containsMatchIn(words) || common.containsMatchIn(words)) found += "${file.name}: $it"
            }
            // In `md/` a Field is data and there is no interface.
            if (file.parentFile?.name != "md") shown.findAll(code).map { it.groupValues[2] }.forEach {
                // Brands and units are the same everywhere.
                val words = template.replace(it, "").replace("Bruh", "")
                if (words.count(Char::isLetter) > 2) found += "${file.name}: $it"
            }
        }
        assertEquals("Move these to strings.xml", emptyList<String>(), found.distinct())
    }
}
