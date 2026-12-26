package org.lorelearn.app

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.view.View
import android.widget.RemoteViews
import org.json.JSONArray
import org.json.JSONObject
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Locale
import java.util.TimeZone

/** Everything the widgets know comes from the snapshot the app last sent. */
object Store {
  private fun prefs(c: Context) = c.getSharedPreferences("widgets", Context.MODE_PRIVATE)
  fun snapshot(c: Context): JSONObject? =
    prefs(c).getString("snapshot", null)?.let { runCatching { JSONObject(it) }.getOrNull() }
  fun saveSnapshot(c: Context, json: String) = prefs(c).edit().putString("snapshot", json).apply()
  // Keep the user's launcher styling but discard course IDs, answers, queued
  // ratings and all other learner data together before redrawing the widgets.
  @Synchronized fun clearLearner(c: Context) {
    val p = prefs(c)
    val edit = p.edit()
    val appearance = Regex("""w\d+\.(look|tint|alpha)""")
    p.all.keys.filterNot(appearance::matches).forEach { edit.remove(it) }
    edit.commit()
  }
  fun get(c: Context, id: Int, key: String, fallback: String = "") = prefs(c).getString("w$id.$key", fallback) ?: fallback
  fun set(c: Context, id: Int, key: String, value: String) = prefs(c).edit().putString("w$id.$key", value).apply()
  fun forget(c: Context, id: Int) {
    val edit = prefs(c).edit()
    prefs(c).all.keys.filter { it.startsWith("w$id.") }.forEach { edit.remove(it) }
    edit.apply()
  }

  /** Ratings tapped on a widget, waiting for the app to schedule them. */
  @Synchronized fun reviews(c: Context) = JSONArray(prefs(c).getString("reviews", "[]"))
  @Synchronized fun addReview(c: Context, card: String, rating: Int) {
    val queue = reviews(c)
    // One rating per card until the app has applied it, so a double tap counts once.
    if ((0 until queue.length()).any { queue.getJSONObject(it).getString("card") == card }) return
    val now = System.currentTimeMillis() / 1000
    queue.put(JSONObject().put("id", "$card:$now").put("card", card).put("rating", rating).put("ts", now))
    prefs(c).edit().putString("reviews", queue.toString()).commit()
  }
  @Synchronized fun dropReviews(c: Context, ids: JSONArray) {
    val done = (0 until ids.length()).map { ids.getString(it) }.toSet()
    val queue = reviews(c)
    val left = JSONArray()
    for (i in 0 until queue.length()) queue.getJSONObject(i).let { if (it.getString("id") !in done) left.put(it) }
    prefs(c).edit().putString("reviews", left.toString()).commit()
  }
}

/** Days are counted the way the app counts them, in Europe/London. */
private fun day(offset: Int = 0): String {
  val zone = TimeZone.getTimeZone("Europe/London")
  val date = Calendar.getInstance(zone)
  date.add(Calendar.DAY_OF_MONTH, offset)
  return SimpleDateFormat("yyyy-MM-dd", Locale.US).apply { timeZone = zone }.format(date.time)
}
private fun weekday() = (Calendar.getInstance(TimeZone.getTimeZone("Europe/London")).get(Calendar.DAY_OF_WEEK) + 5) % 7

private fun JSONArray?.objects(): List<JSONObject> = if (this == null) emptyList() else (0 until length()).map { getJSONObject(it) }
private fun JSONArray?.strings(): List<String> = if (this == null) emptyList() else (0 until length()).map { getString(it) }

enum class Kind(val label: String) {
  CONTINUE("Continue learning"), DAILY("Daily goal"), STREAK("Streak"), CARDS("Flashcards"),
  COURSES("Courses"), QUESTION("Question of the day"), HEATMAP("Learning heatmap"), QUICK("Quick learn");
  val provider: Class<out LoreWidget> get() = when (this) {
    CONTINUE -> ContinueWidget::class.java
    DAILY -> DailyWidget::class.java
    STREAK -> StreakWidget::class.java
    CARDS -> CardsWidget::class.java
    COURSES -> CoursesWidget::class.java
    QUESTION -> QuestionWidget::class.java
    HEATMAP -> HeatmapWidget::class.java
    QUICK -> QuickWidget::class.java
  }
}

/** `gradient` is 0 for the plain light and dark looks. */
class Palette(val card: Int, val ink: Int, val muted: Int, val track: Int, val accent: Int, val gradient: Int = 0)

private class Tint(val gradient: Int, val deep: Long)

object Render {
  val accents = linkedMapOf("teal" to 0xFF14B8A6, "amber" to 0xFFFFB020, "purple" to 0xFF7C5CFF, "blue" to 0xFF3B82F6, "green" to 0xFF58CC02)

  private val tints = mapOf(
    "teal" to Tint(R.drawable.w_grad_teal, 0xFF096A61), "blue" to Tint(R.drawable.w_grad_blue, 0xFF1C4BA8),
    "amber" to Tint(R.drawable.w_grad_orange, 0xFF9E3D08), "purple" to Tint(R.drawable.w_grad_purple, 0xFF4F2DB3),
    "green" to Tint(R.drawable.w_grad_green, 0xFF255C02), "pink" to Tint(R.drawable.w_grad_pink, 0xFF962555),
    "indigo" to Tint(R.drawable.w_grad_indigo, 0xFF2E358A), "sky" to Tint(R.drawable.w_grad_sky, 0xFF0E5472),
  )

  /** Each kind of widget has its own colour until one is picked for it. */
  private fun own(kind: Kind) = when (kind) {
    Kind.CONTINUE -> "teal"
    Kind.DAILY -> "blue"
    Kind.STREAK -> "amber"
    Kind.CARDS -> "purple"
    Kind.COURSES -> "green"
    Kind.QUESTION -> "pink"
    Kind.HEATMAP -> "indigo"
    Kind.QUICK -> "sky"
  }

  private fun palette(c: Context, kind: Kind, id: Int, snapshot: JSONObject?): Palette {
    val look = Store.get(c, id, "look", "colour")
    val picked = Store.get(c, id, "tint")
    if (look == "colour") {
      val tint = tints.getValue(picked.ifEmpty { own(kind) })
      return Palette(tint.deep.toInt(), 0xFFFFFFFF.toInt(), 0xE6FFFFFF.toInt(), 0x45FFFFFF, 0xFFFFE066.toInt(), tint.gradient)
    }
    val theme = if (look == "app") snapshot?.optString("theme").orEmpty() else look
    val night = c.resources.configuration.uiMode and 0x30 == 0x20
    val dark = theme == "dark" || (theme != "light" && night)
    val accent = (accents[picked] ?: 0xFF14B8A6).toInt()
    return if (dark) Palette(0xFF1C1F2B.toInt(), 0xFFF2F3F7.toInt(), 0xFFA9AEC2.toInt(), 0xFF353949.toInt(), accent)
    else Palette(0xFFFFFFFF.toInt(), 0xFF2B2D42.toInt(), 0xFF6B7085.toInt(), 0xFFE3E5EB.toInt(), accent)
  }

  fun update(c: Context, kind: Kind, id: Int) {
    val manager = AppWidgetManager.getInstance(c)
    manager.updateAppWidget(id, views(c, kind, id, manager.getAppWidgetOptions(id)))
  }

  fun updateAll(c: Context) {
    val manager = AppWidgetManager.getInstance(c)
    for (kind in Kind.entries) manager.getAppWidgetIds(ComponentName(c, kind.provider)).forEach { update(c, kind, it) }
  }

  fun open(c: Context, id: Int, path: String, course: String): PendingIntent {
    val intent = Intent(c, MainActivity::class.java)
      .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
      .setData(Uri.parse("lore://open/$id?p=${Uri.encode(path)}&c=${Uri.encode(course)}"))
      .putExtra("path", path).putExtra("course", course)
    return PendingIntent.getActivity(c, 0, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
  }

  private fun act(c: Context, kind: Kind, id: Int, verb: String, arg: String = ""): PendingIntent {
    val intent = Intent(c, kind.provider).setAction("org.lorelearn.app.WIDGET")
      .setData(Uri.parse("lore://widget/$id/$verb/${Uri.encode(arg)}"))
      .putExtra("id", id).putExtra("verb", verb).putExtra("arg", arg)
    return PendingIntent.getBroadcast(c, 0, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
  }

  fun views(c: Context, kind: Kind, id: Int, options: Bundle): RemoteViews {
    val snapshot = Store.snapshot(c)
    val p = palette(c, kind, id, snapshot)
    val width = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 160)
    val height = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT, 160)
    return Builder(c, kind, id, p, snapshot, width, height).build()
  }

  private class Builder(
    val c: Context, val kind: Kind, val id: Int, val p: Palette, val snapshot: JSONObject?,
    val width: Int, val height: Int,
  ) {
    val v = RemoteViews(c.packageName, R.layout.w_base)
    val narrow = width < 230
    val short = height < 110
    val tall = height >= 250
    val courses = snapshot?.optJSONArray("courses").objects()
    val course = Store.get(c, id, "course").let { chosen ->
      courses.find { it.getString("id") == chosen }
        ?: courses.find { it.getString("id") == snapshot?.optString("active") } ?: courses.firstOrNull()
    }
    val courseId = course?.optString("id").orEmpty()
    var buttons: RemoteViews? = null
    var perRow = 0

    fun text(view: Int, value: String, colour: Int = p.ink) {
      v.setViewVisibility(view, View.VISIBLE)
      v.setTextViewText(view, value)
      v.setTextColor(view, colour)
    }
    fun head(value: String) = text(R.id.w_head, value, p.muted)
    fun title(value: String) = text(R.id.w_title, value)
    fun big(value: String, colour: Int = p.ink) = text(R.id.w_big, value, colour)
    fun sub(value: String) = text(R.id.w_sub, value, p.muted)

    fun progress(done: Int, total: Int) {
      v.setViewVisibility(R.id.w_bar, View.VISIBLE)
      v.setImageViewBitmap(R.id.w_bar, bar(done, total))
    }
    fun picture(bitmap: Bitmap, description: String) {
      v.setViewVisibility(R.id.w_picture, View.VISIBLE)
      v.setImageViewBitmap(R.id.w_picture, bitmap)
      v.setContentDescription(R.id.w_picture, description)
    }
    fun row(value: String, click: PendingIntent?, colour: Int = p.ink, fill: Int = 0) {
      val item = RemoteViews(c.packageName, R.layout.w_row)
      item.setTextViewText(R.id.w_row_text, value)
      item.setTextColor(R.id.w_row_text, colour)
      item.setImageViewResource(R.id.w_row_bg, R.drawable.w_chip)
      val colourful = p.gradient != 0
      item.setInt(R.id.w_row_bg, "setColorFilter", if (fill != 0) fill else if (colourful) -1 else p.track)
      item.setInt(R.id.w_row_bg, "setImageAlpha", if (fill == -1) 255 else if (colourful) 56 else 120)
      if (click != null) item.setOnClickPendingIntent(R.id.w_row, click)
      v.addView(R.id.w_rows, item)
    }
    /** Chunky buttons, two to a line when the widget is narrow. */
    fun button(label: String, click: PendingIntent, primary: Boolean = true) {
      val max = if (narrow) 2 else 4
      if (buttons == null || perRow == max) {
        buttons = RemoteViews(c.packageName, R.layout.w_line).also { v.addView(R.id.w_buttons, it) }
        perRow = 0
      }
      val colourful = p.gradient != 0
      val item = RemoteViews(c.packageName, if (primary) R.layout.w_btn else R.layout.w_btn_alt)
      item.setTextViewText(R.id.w_btn_text, label)
      item.setOnClickPendingIntent(R.id.w_btn_text, click)
      if (!primary) item.setTextColor(R.id.w_btn_text, p.ink)
      val face = when {
        colourful -> if (primary) R.drawable.w_lip_white else R.drawable.w_lip_ghost
        !primary -> 0
        else -> when (Store.get(c, id, "tint")) {
          "amber" -> R.drawable.w_lip_amber
          "purple" -> R.drawable.w_lip_purple
          "blue" -> R.drawable.w_lip_blue
          "green" -> R.drawable.w_lip_green
          else -> R.drawable.w_lip
        }
      }
      if (face != 0) item.setInt(R.id.w_btn_text, "setBackgroundResource", face)
      if (colourful && primary) item.setTextColor(R.id.w_btn_text, p.card)
      buttons?.addView(R.id.w_line, item)
      perRow++
    }
    fun go(path: String) = open(c, id, path, courseId)
    fun does(verb: String, arg: String = "") = act(c, kind, id, verb, arg)

    /** The course name doubles as a drop-down that lists the other courses. */
    fun courseMenu(): Boolean {
      if (course == null) return false
      val opened = Store.get(c, id, "menu") == "1"
      v.setViewVisibility(R.id.w_course, View.VISIBLE)
      v.setTextViewText(R.id.w_course, course.getString("title") + if (opened) "  ▴" else "  ▾")
      v.setTextColor(R.id.w_course, p.ink)
      v.setContentDescription(R.id.w_course, "Change course. Now " + course.getString("title"))
      v.setOnClickPendingIntent(R.id.w_course, does("menu"))
      if (!opened) return false
      val fit = if (tall) 6 else if (short) 1 else 3
      val from = Store.get(c, id, "page", "0").toInt().let { if (it >= courses.size) 0 else it }
      courses.drop(from).take(fit).forEach {
        val chosen = it.getString("id") == courseId
        row((if (chosen) "✓ " else "") + it.getString("title"), does("course", it.getString("id")), if (chosen) p.accent else p.ink)
      }
      if (courses.size > fit) row("More courses", does("page", (from + fit).toString()), p.muted)
      return true
    }

    fun build(): RemoteViews {
      v.setImageViewResource(R.id.w_bg, if (p.gradient != 0) p.gradient else R.drawable.w_card)
      v.setInt(R.id.w_bg, "setColorFilter", if (p.gradient != 0) 0 else p.card)
      v.setInt(R.id.w_bg, "setImageAlpha", Store.get(c, id, "alpha", "255").toInt())
      v.removeAllViews(R.id.w_rows)
      v.removeAllViews(R.id.w_buttons)
      for (view in listOf(R.id.w_head, R.id.w_course, R.id.w_title, R.id.w_big, R.id.w_sub, R.id.w_bar, R.id.w_picture))
        v.setViewVisibility(view, View.GONE)
      v.setOnClickPendingIntent(R.id.w_root, go("/"))
      // Pip stays out of the smallest sizes, and holds still when animations are off.
      val room = width >= 110 && height >= 110
      val still = Settings.Global.getFloat(c.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f
      v.setViewVisibility(R.id.w_pip, if (room && !still) View.VISIBLE else View.GONE)
      v.setViewVisibility(R.id.w_pip_still, if (room && still) View.VISIBLE else View.GONE)
      if (snapshot == null) {
        title("Connect to Lore")
        sub("Open the app to show progress.")
        return v
      }
      when (kind) {
        Kind.CONTINUE -> continueLearning()
        Kind.DAILY -> daily()
        Kind.STREAK -> streak()
        Kind.CARDS -> cards()
        Kind.COURSES -> overview()
        Kind.QUESTION -> question()
        Kind.HEATMAP -> heatmap()
        Kind.QUICK -> quick()
      }
      return v
    }

    fun continueLearning() {
      if (courseMenu()) return
      val course = course ?: return empty("No course yet", "Create one", "/new-course")
      val next = course.optJSONObject("next")
      val done = course.getInt("done")
      val total = course.getInt("total").coerceAtLeast(1)
      title(next?.getString("title") ?: "Course complete")
      if (!narrow && next != null) sub(next.getString("unit"))
      progress(done, total)
      if (tall) {
        sub("${done * 100 / total}% complete · $done of $total lessons")
        course.optJSONArray("upcoming").strings().forEach { row(it, null, p.muted) }
      }
      button(if (next == null) "Review" else "Resume", go(if (next == null) "/study" else "/lesson/${next.getString("id")}"))
    }

    fun today() = snapshot!!.optString("day") == day()

    fun daily() {
      val xp = if (today()) snapshot!!.optInt("xp") else 0
      val goal = snapshot!!.optInt("goal", 30).coerceAtLeast(1)
      val lessons = if (today()) snapshot.optInt("lessons") else 0
      head("Daily goal")
      if (!short) picture(ring(xp, goal), "$xp of $goal XP today")
      title("$xp / $goal XP")
      if (!narrow || tall) sub("$lessons lesson${if (lessons == 1) "" else "s"} today")
      if (!narrow) button(if (xp >= goal) "Keep going" else "Start learning", go("/"))
    }

    fun streak() {
      val days = snapshot!!.optJSONArray("days").strings().toSet()
      val last = snapshot.optString("last")
      val freezes = snapshot.optInt("freezes")
      val gap = (0..(freezes + 1)).firstOrNull { day(-it) == last }
      val count = if (gap == null) 0 else snapshot.optInt("streak")
      if (width < 110) {
        big("$count", if (p.gradient != 0) p.accent else AMBER)
        return
      }
      head("Streak")
      picture(flame(count, gap == 0), "$count day streak")
      title(when {
        gap == 0 -> "Done for today!"
        gap == 1 -> "Keep it alive"
        gap != null -> "Saved by ⚡"
        else -> "Start a new streak"
      })
      if (!narrow || tall) {
        val monday = -weekday()
        sub((0..6).joinToString("  ") { if (day(monday + it) in days) "●" else "○" } + "   $freezes save${if (freezes == 1) "" else "s"}")
      }
      if (!narrow && gap != 0) button("Practise now", go("/"))
    }

    fun cards() {
      if (courseMenu()) return
      val course = course ?: return empty("No course yet", "Create one", "/new-course")
      val now = System.currentTimeMillis() / 1000
      val rated = Store.reviews(c).objects().map { it.getString("card") }.toSet()
      val due = course.optJSONArray("cards").objects().filter { it.getLong("due") <= now && it.getString("id") !in rated }
      if (due.isEmpty()) {
        big("All done", p.accent)
        sub("No cards are due.")
        button("Study", go("/study"), false)
        return
      }
      val card = due[Math.floorMod(Store.get(c, id, "card", "0").toInt(), due.size)]
      val revealed = Store.get(c, id, "shown") == card.getString("id")
      head("${due.size} due")
      big(card.getString("front"))
      val reading = card.optString("reading")
      if (reading.isNotEmpty()) sub(reading)
      if (revealed) {
        title(card.getString("back"))
        val ratings = listOf("Again" to 1, "Hard" to 2, "Good" to 3, "Easy" to 4)
        for ((label, rating) in ratings) button(label, does("rate", "$rating|${card.getString("id")}"), rating == 3)
      } else {
        button("Reveal", does("reveal", card.getString("id")))
        button("Next", does("next"), false)
      }
    }

    fun overview() {
      head("Courses")
      if (courses.isEmpty()) return empty("No course yet", "Create one", "/new-course")
      val pinned = Store.get(c, id, "pins").split(",").filter { it.isNotEmpty() }
      val list = courses.sortedByDescending { it.getString("id") in pinned }.take(if (tall) 6 else 3)
      for (item in list) {
        val total = item.getInt("total").coerceAtLeast(1)
        val next = item.optJSONObject("next")?.getString("title")
        row("${item.getInt("done") * 100 / total}%  ·  ${item.getString("title")}" + if (tall && next != null) "\nNext: $next" else "",
          open(c, id, "/", item.getString("id")))
      }
    }

    fun question() {
      if (courseMenu()) return
      val questions = course?.optJSONArray("questions").objects()
      if (questions.isEmpty()) return empty("Finish a lesson to unlock questions", "Start", "/")
      val number = (System.currentTimeMillis() / 86_400_000L % questions.size).toInt()
      val item = questions[number]
      val options = item.getJSONArray("options").strings()
      val key = "${day()}:$courseId"
      val answered = Store.get(c, id, "answer").split("|").takeIf { it.size == 2 && it[0] == key }?.get(1)?.toIntOrNull()
      title(item.getString("q"))
      // Very large text cannot fit the choices into a short widget.
      if (!tall && answered == null && c.resources.configuration.fontScale > 1.5f) return button("Answer in Lore", go("/"))
      val correct = item.getInt("correct")
      options.forEachIndexed { index, option ->
        when {
          answered == null -> row(option, does("answer", "$key|$index"))
          index == correct -> row("✓ $option", null, if (p.gradient != 0) 0xFF1F6B02.toInt() else p.ink, if (p.gradient != 0) -1 else GREEN)
          index == answered -> row("✗ $option", null, if (p.gradient != 0) 0xFFB3121B.toInt() else p.ink, if (p.gradient != 0) -1 else RED)
          tall -> row(option, null, p.muted)
        }
      }
      if (answered != null) sub((if (answered == correct) "Correct! " else "Not quite. ") + item.optString("why"))
    }

    fun heatmap() {
      val days = snapshot!!.optJSONArray("days").strings().toSet()
      val week = (0..6).count { day(-it) in days }
      val month = (0..29).count { day(-it) in days }
      head("Learning · $week day${if (week == 1) "" else "s"} this week")
      picture(grid(days), "$month active days in the last 30")
      if (tall) sub("$month of the last 30 days · ${snapshot.optInt("streak")} day streak")
    }

    fun quick() {
      if (courseMenu()) return
      val next = course?.optJSONObject("next")
      button("Resume", go(if (next == null) "/" else "/lesson/${next.getString("id")}"))
      button("Revise", go("/study/flashcards"), false)
      if (!narrow) {
        button("New", go("/new-course"), false)
        button("Ask Pip", go("/pip"), false)
      }
    }

    fun empty(message: String, action: String, path: String) {
      title(message)
      button(action, go(path))
    }

    private fun bitmap(w: Int, h: Int) = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
    private fun paint(colour: Int) = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = colour }

    fun bar(done: Int, total: Int): Bitmap {
      val out = bitmap(600, 30)
      val canvas = Canvas(out)
      canvas.drawRoundRect(RectF(0f, 0f, 600f, 30f), 15f, 15f, paint(p.track))
      if (done > 0) canvas.drawRoundRect(RectF(0f, 0f, maxOf(30f, 600f * done / total), 30f), 15f, 15f, paint(p.accent))
      return out
    }

    fun ring(done: Int, goal: Int): Bitmap {
      val out = bitmap(200, 200)
      val canvas = Canvas(out)
      val line = paint(p.track).apply { style = Paint.Style.STROKE; strokeWidth = 24f; strokeCap = Paint.Cap.ROUND }
      val box = RectF(16f, 16f, 184f, 184f)
      canvas.drawOval(box, line)
      line.color = if (done >= goal && p.gradient == 0) GREEN else p.accent
      canvas.drawArc(box, -90f, 360f * minOf(done, goal) / goal, false, line)
      val label = paint(p.ink).apply { textAlign = Paint.Align.CENTER; textSize = 48f; isFakeBoldText = true }
      canvas.drawText("${done * 100 / goal}%", 100f, 118f, label)
      return out
    }

    fun flame(count: Int, lit: Boolean): Bitmap {
      val out = bitmap(200, 200)
      val canvas = Canvas(out)
      val shape = android.graphics.Path().apply {
        moveTo(100f, 6f)
        cubicTo(120f, 55f, 178f, 70f, 174f, 128f)
        cubicTo(171f, 170f, 140f, 196f, 100f, 196f)
        cubicTo(58f, 196f, 26f, 170f, 26f, 128f)
        cubicTo(26f, 96f, 44f, 82f, 56f, 62f)
        cubicTo(62f, 82f, 70f, 90f, 80f, 94f)
        cubicTo(76f, 58f, 86f, 30f, 100f, 6f)
        close()
      }
      canvas.drawPath(shape, paint(if (!lit) p.track else if (p.gradient != 0) p.accent else AMBER))
      val label = paint(if (!lit) p.ink else if (p.gradient != 0) p.card else 0xFFFFFFFF.toInt()).apply { textAlign = Paint.Align.CENTER; textSize = 72f; isFakeBoldText = true }
      canvas.drawText("$count", 100f, 160f, label)
      return out
    }

    fun grid(days: Set<String>): Bitmap {
      val weeks = if (narrow) 9 else if (tall) 13 else 22
      val cell = 40
      val out = bitmap(weeks * cell, 7 * cell)
      val canvas = Canvas(out)
      val start = -weekday() - (weeks - 1) * 7
      for (week in 0 until weeks) for (weekday in 0..6) {
        val offset = start + week * 7 + weekday
        if (offset > 0) continue
        canvas.drawRoundRect(RectF(week * cell + 3f, weekday * cell + 3f, week * cell + 37f, weekday * cell + 37f), 10f, 10f,
          paint(if (day(offset) in days) p.accent else p.track))
      }
      return out
    }
  }

  private val AMBER = 0xFFFFB020.toInt()
  private val GREEN = 0xFF3CBF5A.toInt()
  private val RED = 0xFFFF5A5F.toInt()
}

abstract class LoreWidget(private val kind: Kind) : AppWidgetProvider() {
  override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
    ids.forEach { Render.update(context, kind, it) }
  }

  override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, id: Int, options: Bundle) {
    Render.update(context, kind, id)
  }

  override fun onDeleted(context: Context, ids: IntArray) {
    ids.forEach { Store.forget(context, it) }
  }

  override fun onReceive(context: Context, intent: Intent) {
    super.onReceive(context, intent)
    if (intent.action == Intent.ACTION_TIMEZONE_CHANGED || intent.action == Intent.ACTION_MY_PACKAGE_REPLACED) {
      Render.updateAll(context)
      return
    }
    if (intent.action != "org.lorelearn.app.WIDGET") return
    // The launcher may deliver a tap sent just before the user disconnected.
    if (Store.snapshot(context) == null) return
    val id = intent.getIntExtra("id", AppWidgetManager.INVALID_APPWIDGET_ID)
    if (id == AppWidgetManager.INVALID_APPWIDGET_ID) return
    val arg = intent.getStringExtra("arg").orEmpty()
    fun set(key: String, value: String) = Store.set(context, id, key, value)
    when (intent.getStringExtra("verb")) {
      "menu" -> { set("menu", if (Store.get(context, id, "menu") == "1") "" else "1"); set("page", "0") }
      "page" -> set("page", arg)
      "course" -> { set("course", arg); set("menu", ""); set("card", "0"); set("shown", "") }
      "reveal" -> set("shown", arg)
      "next" -> { set("card", (Store.get(context, id, "card", "0").toInt() + 1).toString()); set("shown", "") }
      "rate" -> {
        val (rating, card) = arg.split("|", limit = 2)
        Store.addReview(context, card, rating.toInt())
        set("shown", "")
      }
      "answer" -> set("answer", arg)
    }
    // A rating changes what every flashcard widget should show.
    Render.updateAll(context)
  }
}

class ContinueWidget : LoreWidget(Kind.CONTINUE)
class DailyWidget : LoreWidget(Kind.DAILY)
class StreakWidget : LoreWidget(Kind.STREAK)
class CardsWidget : LoreWidget(Kind.CARDS)
class CoursesWidget : LoreWidget(Kind.COURSES)
class QuestionWidget : LoreWidget(Kind.QUESTION)
class HeatmapWidget : LoreWidget(Kind.HEATMAP)
class QuickWidget : LoreWidget(Kind.QUICK)
