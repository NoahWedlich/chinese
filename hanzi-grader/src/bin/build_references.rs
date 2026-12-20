use std::fs::File;
use hanzi_grader::reference::ReferenceCollection;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let input_path = "data/graphics.txt";
    let output_path_json = "data/hanzi_refs.json";
    let output_path_bin = "data/hanzi_refs.bin";

    println!("Reading {}...", input_path);
    let file = File::open(input_path)?;

    let collection = ReferenceCollection::from_text_file(
        file
    )?;

    println!("Parsed {} characters.", collection.characters.len());
    collection.save_to_json(output_path_json)?;
    println!("Saved JSON bundle to {}", output_path_json);
    collection.save_to_bin(output_path_bin)?;
    println!("Saved binary bundle to {}", output_path_bin);

    Ok(())
}