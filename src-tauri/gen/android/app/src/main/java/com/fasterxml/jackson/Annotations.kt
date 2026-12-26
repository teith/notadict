package com.fasterxml.jackson.annotation

// See ObjectMapper.kt.

annotation class JsonAutoDetect {
  enum class Visibility { ANY }
}

enum class PropertyAccessor { FIELD }
