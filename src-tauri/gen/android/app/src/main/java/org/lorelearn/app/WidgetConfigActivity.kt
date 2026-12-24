package org.lorelearn.app

import android.app.Activity
import android.appwidget.AppWidgetManager
import android.content.Intent
import android.os.Bundle
import android.widget.ArrayAdapter
import android.widget.Button
import android.widget.CheckBox
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.SeekBar
import android.widget.Spinner
import android.widget.TextView
import android.widget.AdapterView
import android.view.View

/** Settings for one widget, with the widget itself drawn above them. */
class WidgetConfigActivity : Activity() {
  private var id = AppWidgetManager.INVALID_APPWIDGET_ID

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    id = intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id)
    val manager = AppWidgetManager.getInstance(this)
    val provider = manager.getAppWidgetInfo(id)?.provider?.className
    val kind = Kind.entries.find { it.provider.name == provider } ?: return finish()
    setResult(RESULT_CANCELED)
    setTitle(kind.label + " widget")

    val density = resources.displayMetrics.density
    fun dp(value: Int) = (value * density).toInt()
    val preview = FrameLayout(this)
    fun draw() {
      preview.removeAllViews()
      preview.addView(Render.views(this, kind, id, manager.getAppWidgetOptions(id)).apply(this, preview))
      Render.update(this, kind, id)
    }
    val list = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(20), dp(20), dp(20), dp(20)) }
    val wide = manager.getAppWidgetOptions(id).getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 300)
    val high = manager.getAppWidgetOptions(id).getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT, 180)
    list.addView(preview, LinearLayout.LayoutParams(dp(wide.coerceIn(70, 340)), dp(high.coerceIn(70, 340))))

    fun label(value: String) = list.addView(TextView(this).apply { text = value; setPadding(0, dp(16), 0, dp(4)) })
    fun choose(name: String, key: String, values: List<String>, names: List<String>, fallback: String) {
      label(name)
      val spinner = Spinner(this)
      spinner.adapter = ArrayAdapter(this, android.R.layout.simple_spinner_dropdown_item, names)
      spinner.contentDescription = name
      spinner.setSelection(values.indexOf(Store.get(this, id, key, fallback)).coerceAtLeast(0))
      spinner.onItemSelectedListener = object : AdapterView.OnItemSelectedListener {
        override fun onItemSelected(parent: AdapterView<*>?, view: View?, position: Int, row: Long) {
          Store.set(this@WidgetConfigActivity, id, key, values[position])
          draw()
        }
        override fun onNothingSelected(parent: AdapterView<*>?) {}
      }
      list.addView(spinner)
    }
    val courses = Store.snapshot(this)?.optJSONArray("courses")
    val ids = (0 until (courses?.length() ?: 0)).map { courses!!.getJSONObject(it).getString("id") }
    val titles = (0 until (courses?.length() ?: 0)).map { courses!!.getJSONObject(it).getString("title") }
    if (kind in listOf(Kind.CONTINUE, Kind.CARDS, Kind.QUESTION, Kind.QUICK) && ids.isNotEmpty())
      choose("Course", "course", listOf("") + ids, listOf("Same as the app") + titles, "")
    if (kind == Kind.COURSES) {
      label("Pinned courses")
      ids.forEachIndexed { index, course ->
        list.addView(CheckBox(this).apply {
          text = titles[index]
          isChecked = course in Store.get(context, id, "pins").split(",")
          setOnCheckedChangeListener { _, on ->
            val pins = Store.get(context, id, "pins").split(",").filter { it.isNotEmpty() && it != course }
            Store.set(context, id, "pins", (if (on) pins + course else pins).joinToString(","))
            draw()
          }
        })
      }
    }
    choose("Look", "look", listOf("colour", "app", "light", "dark"), listOf("Colourful", "Same as the app", "Light", "Dark"), "colour")
    val tints = listOf("") + Render.accents.keys
    choose("Colour", "tint", tints, listOf("Automatic") + Render.accents.keys.map { it.replaceFirstChar(Char::uppercase) }, "")
    label("Background strength")
    list.addView(SeekBar(this).apply {
      max = 255
      progress = Store.get(context, id, "alpha", "255").toInt()
      contentDescription = "Background strength"
      setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
        override fun onProgressChanged(bar: SeekBar?, value: Int, user: Boolean) {
          if (user) { Store.set(context, id, "alpha", value.toString()); draw() }
        }
        override fun onStartTrackingTouch(bar: SeekBar?) {}
        override fun onStopTrackingTouch(bar: SeekBar?) {}
      })
    })
    list.addView(Button(this).apply {
      text = "Done"
      setOnClickListener {
        setResult(RESULT_OK, Intent().putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, this@WidgetConfigActivity.id))
        finish()
      }
    })
    setContentView(ScrollView(this).apply { addView(list); fitsSystemWindows = true })
    draw()
  }
}
