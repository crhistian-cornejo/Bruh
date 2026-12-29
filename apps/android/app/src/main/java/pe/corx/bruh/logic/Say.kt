// Words chosen where there is no Android to hand: the screen puts them into the language of the app.
package pe.corx.bruh.logic

import android.content.res.Resources

/** A string, or a plural when there is a `count`, with what goes inside it. */
data class Say(val id: Int, val args: List<Any> = emptyList(), val count: Int? = null) {
    fun words(resources: Resources): String =
        if (count == null) resources.getString(id, *args.toTypedArray()) else resources.getQuantityString(id, count, *args.toTypedArray())
    companion object { fun of(id: Int, vararg args: Any) = Say(id, args.toList()) }
}
