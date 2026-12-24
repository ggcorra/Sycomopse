// gifuct-js serve solo per le anteprime GIF delle schermate TFT di OpenKey:
// l'app non carica immagini GIF sulle tastiere, quindi basta uno stub.
export function parseGIF(_data: ArrayBuffer): unknown {
  throw new Error("GIF non supportate in questa app.");
}

export function decompressFrames(_gif: unknown, _buildImagePatches?: boolean): unknown[] {
  throw new Error("GIF non supportate in questa app.");
}
