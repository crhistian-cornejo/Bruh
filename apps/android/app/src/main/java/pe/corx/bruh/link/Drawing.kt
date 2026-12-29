// A diagram already laid out by the Rust of the link (`bruh_diagram::Drawing`): here it is only painted.
package pe.corx.bruh.link

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.*

@Serializable data class Drawing(
    val title: String? = null, val width: Float = 0f, val height: Float = 0f,
    val groups: List<Frame> = emptyList(), val edges: List<Edge> = emptyList(), val nodes: List<Node> = emptyList(),
) {
    @Serializable data class Frame(val x: Float, val y: Float, val w: Float, val h: Float, val title: String = "")
    /** `at` is the middle of its label; `points` and `at` come in pairs, x and y. */
    @Serializable data class Edge(
        val points: List<List<Float>> = emptyList(), val dashed: Boolean = false, val thick: Boolean = false, val curved: Boolean = false,
        val start: String = "none", val end: String = "none", val label: List<String> = emptyList(), val at: List<Float> = listOf(0f, 0f),
    )
    @Serializable data class Node(val x: Float, val y: Float, val w: Float, val h: Float, val shape: String = "box", val lines: List<String> = emptyList())
}

/** Null for a null, and for one with nothing in it. */
fun drawing(value: JsonElement): Drawing? =
    if (value is JsonNull) null else Words.decodeFromJsonElement(Drawing.serializer(), value).takeIf { it.width > 0 && it.height > 0 && it.nodes.isNotEmpty() }
