# URL to Markdown Conversion Scripts

These scripts use the `markitdown` library to convert URLs and files to Markdown, replicating the behavior of the markitdown MCP server.

## Installation

Install the required dependencies:

```bash
pip install -r requirements.txt
```

Or install markitdown directly:

```bash
pip install markitdown
```

## Scripts

### 1. url_to_markdown.py

Simple script to convert a single URL to Markdown.

**Usage:**
```bash
python url_to_markdown.py <URL>
```

**Examples:**
```bash
# Convert a documentation page
python url_to_markdown.py https://docs.rs/bevy/0.17.3/bevy/

# Convert a GitHub README
python url_to_markdown.py https://github.com/bevyengine/bevy/blob/main/README.md

# Convert a local file
python url_to_markdown.py file:///C:/path/to/document.pdf
```

### 2. url_to_markdown_advanced.py

Advanced script with multiple options and features.

**Usage:**
```bash
python url_to_markdown_advanced.py [OPTIONS] <URI> [URI...]
```

**Options:**
- `-o, --output FILE` - Save output to a file (only with single URI)
- `-q, --quiet` - Suppress progress messages
- `-h, --help` - Show help message

**Examples:**
```bash
# Convert and save to file
python url_to_markdown_advanced.py https://docs.rs/bevy/latest/bevy/ -o bevy_docs.md

# Convert multiple URLs
python url_to_markdown_advanced.py https://example.com https://another.com

# Quiet mode (no progress messages)
python url_to_markdown_advanced.py -q https://example.com > output.md
```

## Supported URI Schemes

The markitdown library supports:

- **http://** and **https://** - Web pages
- **file://** - Local files (PDF, DOCX, PPTX, XLSX, images, etc.)
- **data:** - Data URIs

## Supported File Types

When using `file://` URIs, markitdown can convert:

- **Documents:** PDF, DOCX, PPTX, XLSX
- **Images:** JPG, PNG, GIF (with optional image description)
- **Audio:** MP3, WAV (with transcription support)
- **Video:** MP4 (with transcription support)
- **Archives:** ZIP
- **Code:** Various programming languages
- **Web:** HTML, XML

## How It Works

These scripts replicate the exact behavior of the markitdown MCP server:

1. **Initialize MarkItDown:** Create a `MarkItDown()` instance
2. **Convert URI:** Call `md.convert(uri)` with the target URI
3. **Extract Content:** Get the markdown from `result.text_content`

### Core Code

```python
from markitdown import MarkItDown

# Initialize converter
md = MarkItDown()

# Convert URI to markdown
result = md.convert("https://example.com")

# Get markdown content
markdown_content = result.text_content
```

## Integration with LLM (Optional)

For enhanced conversion (especially for images), you can integrate with an LLM:

```python
from markitdown import MarkItDown
from openai import OpenAI

# Initialize with LLM client
client = OpenAI(api_key="your-api-key")
md = MarkItDown(llm_client=client, llm_model="gpt-4o")

# Now image descriptions and other enhancements are available
result = md.convert("https://example.com/image.jpg")
```

## Comparison with MCP Server

The MCP server tool `mcp_markitdown_convert_to_markdown` does exactly this:

```python
# What the MCP server does internally:
def convert_to_markdown(uri: str) -> str:
    md = MarkItDown()
    result = md.convert(uri)
    return result.text_content
```

Your scripts replicate this behavior exactly!

## Troubleshooting

### Import Error
```
ModuleNotFoundError: No module named 'markitdown'
```
**Solution:** Install markitdown: `pip install markitdown`

### URL Access Error
```
Error converting URL: HTTP Error 403: Forbidden
```
**Solution:** Some websites block automated access. Try with different URLs or add user-agent headers (requires extending the script).

### File Not Found
```
Error converting URL: No such file or directory
```
**Solution:** Ensure file URIs use the correct format: `file:///absolute/path/to/file`

## Advanced Usage Examples

### Batch Processing URLs

```bash
# Process multiple documentation pages
python url_to_markdown_advanced.py \
    https://docs.rs/bevy/latest/bevy/ \
    https://docs.rs/bevy_atmosphere/latest/bevy_atmosphere/ \
    > combined_docs.md
```

### Integration in Shell Scripts

```bash
#!/bin/bash
# fetch_docs.sh - Fetch and convert multiple documentation pages

URLS=(
    "https://docs.rs/bevy/0.17.3/bevy/solari/"
    "https://bevyengine.org/news/bevy-0-17/"
)

for url in "${URLS[@]}"; do
    filename=$(echo "$url" | sed 's/[^a-zA-Z0-9]/_/g').md
    python url_to_markdown_advanced.py "$url" -o "$filename"
    echo "Saved: $filename"
done
```

### PowerShell Integration

```powershell
# Fetch and convert a URL
$url = "https://docs.rs/bevy/latest/bevy/"
$output = "bevy_docs.md"

python url_to_markdown_advanced.py $url -o $output

# Read and display the content
Get-Content $output
```

## References

- [markitdown GitHub](https://github.com/microsoft/markitdown)
- [markitdown PyPI](https://pypi.org/project/markitdown/)
- [Bevy Documentation](https://docs.rs/bevy/)
