package org.baremetal.llm;

import org.baremetal.llm.engine.NativeBridge;

/**
 * Token callback for runs with thinking mode off, where the engine must never
 * emit reasoning parts: one that arrives fails the test instead of being lost.
 */
public abstract class AnswerOnlyCallback implements NativeBridge.TokenCallback {
    @Override
    public final void onTokenPart(int tokenId, String piece, int kind, long ttftNs, int prefillTokens,
                                  long prefillNs, int decodeTokens, long decodeNs, int position) {
        throw new AssertionError("unexpected reasoning part kind=" + kind + " with thinking off");
    }
}
