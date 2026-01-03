#!/usr/bin/env python3
"""
Convert a URL to Markdown using markitdown library.
This replicates the behavior of the markitdown MCP server.
"""

import sys
from markitdown import MarkItDown


def convert_url_to_markdown(uri: str) -> str:
    """
    Convert a resource (URL, file path, or data URI) to markdown.
    
    Args:
        uri: The URI to convert (http:, https:, file:, or data:)
        
    Returns:
        The markdown content as a string
    """
    # Initialize MarkItDown converter
    md = MarkItDown()
    
    # Convert the URI to markdown
    # The convert() method handles URLs, file paths, and data URIs
    result = md.convert(uri)
    
    # Return the text content
    return result.text_content


def main():
    """Main entry point for the script."""
    if len(sys.argv) < 2:
        print("Usage: python url_to_markdown.py <URL>")
        print("\nExamples:")
        print("  python url_to_markdown.py https://docs.rs/bevy/0.17.3/bevy/")
        print("  python url_to_markdown.py file:///path/to/document.pdf")
        print("  python url_to_markdown.py data:text/plain;base64,SGVsbG8gV29ybGQ=")
        sys.exit(1)
    
    uri = sys.argv[1]
    
    try:
        print(f"Converting: {uri}\n")
        print("-" * 80)
        
        # Convert the URI to markdown
        markdown_content = convert_url_to_markdown(uri)
        
        # Output the markdown
        print(markdown_content)
        
    except Exception as e:
        print(f"Error converting URL: {e}", file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
