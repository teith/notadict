package com.fasterxml.jackson.databind

import com.fasterxml.jackson.annotation.JsonAutoDetect
import com.fasterxml.jackson.annotation.PropertyAccessor
import com.fasterxml.jackson.core.JsonParser

// In place of the library with this name, see build.gradle.kts. Tauri makes its reader of JSON with the first
// window, for commands that want their arguments as objects. Ours take them with getArgs, and the library was
// more than half of all Java code here.

class ObjectMapper {
  fun configure(feature: DeserializationFeature, on: Boolean) = this
  fun disable(feature: DeserializationFeature) = this
  fun enable(feature: DeserializationFeature) = this
  fun setVisibility(of: PropertyAccessor, to: JsonAutoDetect.Visibility) = this
  fun registerModule(module: Module) = this
  fun <T> readValue(text: String, type: Class<T>): T = throw UnsupportedOperationException("getArgs does it")
  fun writeValueAsString(value: Any): String = throw UnsupportedOperationException("resolve does it")
}

enum class DeserializationFeature { FAIL_ON_UNKNOWN_PROPERTIES, FAIL_ON_NULL_FOR_PRIMITIVES }

abstract class Module

abstract class DeserializationContext {
  abstract fun <T> readValue(parser: JsonParser?, type: Class<T>): T
}

abstract class JsonDeserializer<T> {
  abstract fun deserialize(parser: JsonParser?, context: DeserializationContext): T
}
