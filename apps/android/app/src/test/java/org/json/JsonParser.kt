package org.json

internal class JsonParser(private val source: String) {
    private var pos = 0

    fun parseDocument(): Any? {
        skipWhitespace()
        val value = parseValue()
        skipWhitespace()
        if (pos != source.length) fail("unexpected trailing characters")
        return value
    }

    private fun parseValue(): Any? {
        skipWhitespace()
        if (pos >= source.length) fail("unexpected end of JSON")
        return when (val ch = source[pos]) {
            '{' -> parseObject()
            '[' -> parseArray()
            '"' -> parseString()
            't' -> {
                expectLiteral("true")
                true
            }
            'f' -> {
                expectLiteral("false")
                false
            }
            'n' -> {
                expectLiteral("null")
                JSONObject.NULL
            }
            else -> if (ch == '-' || ch.isDigit()) parseNumber() else fail("unexpected character '$ch'")
        }
    }

    private fun parseObject(): JSONObject {
        expect('{')
        val result = JSONObject()
        skipWhitespace()
        if (peek('}')) {
            pos++
            return result
        }
        while (true) {
            skipWhitespace()
            if (!peek('"')) fail("expected object key")
            val key = parseString()
            skipWhitespace()
            expect(':')
            val value = parseValue()
            result.putValue(key, value)
            skipWhitespace()
            when {
                peek(',') -> pos++
                peek('}') -> {
                    pos++
                    return result
                }
                else -> fail("expected ',' or '}'")
            }
        }
    }

    private fun parseArray(): JSONArray {
        expect('[')
        val result = JSONArray()
        skipWhitespace()
        if (peek(']')) {
            pos++
            return result
        }
        while (true) {
            val value = parseValue()
            result.addValue(value)
            skipWhitespace()
            when {
                peek(',') -> pos++
                peek(']') -> {
                    pos++
                    return result
                }
                else -> fail("expected ',' or ']'")
            }
        }
    }

    private fun parseString(): String {
        expect('"')
        val out = StringBuilder()
        while (pos < source.length) {
            val ch = source[pos++]
            when (ch) {
                '"' -> return out.toString()
                '\\' -> {
                    if (pos >= source.length) fail("unterminated escape")
                    when (val esc = source[pos++]) {
                        '"' -> out.append('"')
                        '\\' -> out.append('\\')
                        '/' -> out.append('/')
                        'b' -> out.append('\b')
                        'f' -> out.append('\u000C')
                        'n' -> out.append('\n')
                        'r' -> out.append('\r')
                        't' -> out.append('\t')
                        'u' -> {
                            if (pos + 4 > source.length) fail("short unicode escape")
                            val hex = source.substring(pos, pos + 4)
                            val code = hex.toIntOrNull(16) ?: fail("bad unicode escape $hex")
                            out.append(code.toChar())
                            pos += 4
                        }
                        else -> fail("bad escape '\\$esc'")
                    }
                }
                else -> out.append(ch)
            }
        }
        fail("unterminated string")
        return ""
    }

    private fun parseNumber(): Any {
        val start = pos
        if (peek('-')) pos++
        while (pos < source.length && source[pos].isDigit()) pos++
        var fractional = false
        if (peek('.')) {
            fractional = true
            pos++
            while (pos < source.length && source[pos].isDigit()) pos++
        }
        if (peek('e') || peek('E')) {
            fractional = true
            pos++
            if (peek('+') || peek('-')) pos++
            while (pos < source.length && source[pos].isDigit()) pos++
        }
        val token = source.substring(start, pos)
        if (fractional) return token.toDoubleOrNull() ?: fail("bad number $token")
        val longValue = token.toLongOrNull() ?: fail("bad number $token")
        return if (longValue in Int.MIN_VALUE..Int.MAX_VALUE) longValue.toInt() else longValue
    }

    private fun expectLiteral(literal: String) {
        if (!source.startsWith(literal, pos)) fail("expected $literal")
        pos += literal.length
    }

    private fun expect(ch: Char) {
        if (pos >= source.length || source[pos] != ch) fail("expected '$ch'")
        pos++
    }

    private fun peek(ch: Char): Boolean = pos < source.length && source[pos] == ch

    private fun skipWhitespace() {
        while (pos < source.length && source[pos].isWhitespace()) pos++
    }

    private fun fail(message: String): Nothing = throw JSONException("$message at offset $pos")
}
