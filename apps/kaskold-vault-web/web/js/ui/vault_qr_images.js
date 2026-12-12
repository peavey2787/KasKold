// Save a signed response's QR frames as numbered PNG files, for a computer
// that reads the response from image files instead of this screen.

function responseImageName(prefix, index, total) {
  const width = Math.max(2, String(total).length);
  return `${prefix}-frame-${String(index + 1).padStart(width, '0')}-of-${String(total).padStart(width, '0')}.png`;
}

function sleep(milliseconds) {
  return new Promise(resolve => setTimeout(resolve, milliseconds));
}

async function svgToPngBlob(svg) {
  const source = new Blob([svg], { type: 'image/svg+xml;charset=utf-8' });
  const url = URL.createObjectURL(source);
  try {
    const image = new Image();
    await new Promise((resolve, reject) => {
      image.onload = resolve;
      image.onerror = () => reject(new Error('QR image could not be rendered.'));
      image.src = url;
    });
    const canvas = document.createElement('canvas');
    canvas.width = 1024;
    canvas.height = 1024;
    const context = canvas.getContext('2d');
    if (!context) throw new Error('QR image canvas is unavailable.');
    context.imageSmoothingEnabled = false;
    context.fillStyle = '#ffffff';
    context.fillRect(0, 0, canvas.width, canvas.height);
    context.drawImage(image, 0, 0, canvas.width, canvas.height);
    return await new Promise((resolve, reject) => {
      canvas.toBlob(blob => blob ? resolve(blob) : reject(new Error('QR image could not be encoded.')), 'image/png');
    });
  } finally {
    URL.revokeObjectURL(url);
  }
}

function downloadBlob(blob, filename) {
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement('a');
  anchor.href = url;
  anchor.download = filename;
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  setTimeout(() => URL.revokeObjectURL(url), 0);
}

// Download every frame as a PNG, spaced so the browser keeps each file.
export async function saveQrImages(frames, prefix) {
  for (let index = 0; index < frames.length; index += 1) {
    const blob = await svgToPngBlob(frames[index].svg);
    downloadBlob(blob, responseImageName(prefix, index, frames.length));
    if (index + 1 < frames.length) await sleep(120);
  }
}
