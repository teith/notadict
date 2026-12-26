package androidx.appcompat.app

import androidx.activity.ComponentActivity

/**
 * In place of the library with this name, on which Tauri is built, see build.gradle.kts. The library gives the look
 * of new Androids to widgets on old ones. All that is seen here is a page, and before the first frame a slow phone
 * spent up to a tenth of a second on themes and layouts for widgets that never came.
 */
open class AppCompatActivity : ComponentActivity()
