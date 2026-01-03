#!/usr/bin/env python3
"""
Advanced URL to Markdown converter with options.
This demonstrates more features of the markitdown library.
Supports Google AI Studio for enhanced image descriptions.
"""

import argparse
import os
import sys
from pathlib import Path
from markitdown import MarkItDown


def setup_google_ai_client(api_key: str = None, model: str = "gemini-2.0-flash-exp"):
    """
    Set up Google AI Studio client for enhanced conversions.
    
    Args:
        api_key: Google AI Studio API key. If None, uses GOOGLE_AISTUDIO_KEY_1 or GOOGLE_AISTUDIO_KEY_2
        model: Model name to use (default: gemini-2.0-flash-exp)
        
    Returns:
        Configured Google AI client or None if setup fails
    """
    try:
        import google.generativeai as genai
        
        # Get API key from parameter or environment
        if not api_key:
            api_key = os.getenv('GOOGLE_AISTUDIO_KEY_1') or os.getenv('GOOGLE_AISTUDIO_KEY_2')
        
        if not api_key:
            print("Warning: No Google AI Studio API key provided", file=sys.stderr)
            return None, None
        
        # Configure the API
        genai.configure(api_key=api_key)
        
        return genai, model
        
    except ImportError:
        print("Warning: google-generativeai not installed. Run: pip install google-generativeai", file=sys.stderr)
        return None, None
    except Exception as e:
        print(f"Warning: Failed to setup Google AI client: {e}", file=sys.stderr)
        return None, None


def convert_url_to_markdown(
    uri: str,
    output_file: str = None,
    use_google_ai: bool = False,
    google_api_key: str = None,
    google_model: str = "gemini-2.0-flash-exp"
) -> str:
    """
    Convert a resource to markdown with optional LLM enhancement.
    
    Args:
        uri: The URI to convert
        output_file: Optional file path to save the output
        use_google_ai: Whether to use Google AI Studio for enhanced conversion
        google_api_key: Google AI Studio API key
        google_model: Google model name to use
        
    Returns:
        The markdown content as a string
    """
    # Initialize MarkItDown with optional Google AI
    if use_google_ai:
        client, model = setup_google_ai_client(google_api_key, google_model)
        if client:
            md = MarkItDown(llm_client=client, llm_model=model)
        else:
            print("Falling back to basic conversion without AI enhancement", file=sys.stderr)
            md = MarkItDown()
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
    
    parser.add_argument(
        '--use-ai',
        action='store_true',
        help='Use Google AI Studio for enhanced conversion (e.g., image descriptions)'
    )
    
    parser.add_argument(
        '--api-key',
        help='Google AI Studio API key (default: uses GOOGLE_AISTUDIO_KEY_1/KEY_2 env vars)'
    )
    
    parser.add_argument(
        '--model',
        default='gemini-2.0-flash-exp',
        help='Google AI model to use (default: gemini-2.0-flash-exp)'
    )
    
    args = parser.parse_args()
    
    # Set environment variables if not already set
    if not os.getenv('GOOGLE_AISTUDIO_KEY_1'):
        os.environ['GOOGLE_AISTUDIO_KEY_1'] = 'AIzaSyA6yYnhl1uqB-o_jlS1UGkMxWAdxDjESXU'
    if not os.getenv('GOOGLE_AISTUDIO_KEY_2'):
        os.environ['GOOGLE_AISTUDIO_KEY_2'] = 'AIzaSyBBChhPJo6Gjt3kTkx9NAcBboPD_4UlDOY'
    if not os.getenv('GOOGLE_AISTUDIO_URL'):
        os.environ['GOOGLE_AISTUDIO_URL'] = 'https://aistudio.google.com/apikey'
    if not os.getenv('GOOGLE_AISTUDIO_SERVICE'):
        os.environ['GOOGLE_AISTUDIO_SERVICE'] = 'service-route-optimize'
    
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
            markdown_content = convert_url_to_markdown(
                uri, 
                output_file,
                use_google_ai=args.use_ai,
                google_api_key=args.api_key,
                google_model=args.model
            )
            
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
