package com.fasterxml.jackson.databind.module

import com.fasterxml.jackson.databind.JsonDeserializer
import com.fasterxml.jackson.databind.Module

/** See ObjectMapper.kt. */
class SimpleModule : Module() {
  fun <T> addDeserializer(type: Class<T>, reader: JsonDeserializer<out T>) = this
}
