#!/usr/bin/env python3
"""
Advanced URL to Markdown converter with options.
This demonstrates more features of the markitdown library.
"""

import argparse
import sys
from pathlib import Path
from markitdown import MarkItDown


def convert_url_to_markdown(
    uri: str,
    output_file: str = None,
    llm_client=None,
    llm_model: str = None
) -> str:
    """
    Convert a resource to markdown with optional LLM enhancement.
    
    Args:
        uri: The URI to convert
        output_file: Optional file path to save the output
        llm_client: Optional LLM client for enhanced conversion
        llm_model: Optional LLM model name
        
    Returns:
        The markdown content as a string
    """
    # Initialize MarkItDown with optional LLM
    if llm_client:
        md = MarkItDown(llm_client=llm_client, llm_model=llm_model)
    else:
        md = MarkItDown()
    
    # Convert the URI
    result = md.convert(uri)
    
    # Get the markdown content
    markdown_content = result.text_content
    
    # Save to file if specified
    if output_file:
        output_path = Path(output_file)
        output_path.write_text(markdown_content, encoding='utf-8')
        print(f"Saved to: {output_path}")
    
    return markdown_content


def main():
    """Main entry point with argument parsing."""
    parser = argparse.ArgumentParser(
        description='Convert URLs and files to Markdown using markitdown',
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog="""
Examples:
  # Convert a web page
  python url_to_markdown_advanced.py https://docs.rs/bevy/latest/bevy/
  
  # Save to file
  python url_to_markdown_advanced.py https://example.com -o output.md
  
  # Convert multiple URLs
  python url_to_markdown_advanced.py https://example.com https://another.com
  
  # Convert a local file
  python url_to_markdown_advanced.py file:///path/to/document.pdf
        """
    )
    
    parser.add_argument(
        'uris',
        nargs='+',
        help='One or more URIs to convert (URLs, file paths, or data URIs)'
    )
    
    parser.add_argument(
        '-o', '--output',
        help='Output file path (only valid with single URI)'
    )
    
    parser.add_argument(
        '-q', '--quiet',
        action='store_true',
        help='Suppress progress messages'
    )
    
    args = parser.parse_args()
    
    # Validate output option
    if args.output and len(args.uris) > 1:
        print("Error: --output can only be used with a single URI", file=sys.stderr)
        sys.exit(1)
    
    try:
        for i, uri in enumerate(args.uris):
            if not args.quiet:
                if len(args.uris) > 1:
                    print(f"\n[{i+1}/{len(args.uris)}] Converting: {uri}")
                else:
                    print(f"Converting: {uri}")
                print("-" * 80)
            
            # Convert the URI
            output_file = args.output if len(args.uris) == 1 else None
            markdown_content = convert_url_to_markdown(uri, output_file)
            
            # Print to stdout if not saving to file
            if not output_file:
                print(markdown_content)
                
                if len(args.uris) > 1 and i < len(args.uris) - 1:
                    print("\n" + "=" * 80 + "\n")
        
        if not args.quiet:
            print(f"\n✓ Successfully converted {len(args.uris)} URI(s)")
        
    except Exception as e:
        print(f"Error: {e}", file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
