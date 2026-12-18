use windows::{
    Data::Pdf::{PdfDocument, PdfPageRenderOptions},
    Storage::Streams::{DataReader, DataWriter, InMemoryRandomAccessStream},
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
};
fn pdf_page(data: &[u8], index: u32) -> windows::core::Result<(Vec<u8>, u32)> {
    let doc = {
        let input = InMemoryRandomAccessStream::new()?;
        let writer = DataWriter::CreateDataWriter(&input.GetOutputStreamAt(0)?)?;
        writer.WriteBytes(data)?;
        writer.StoreAsync()?.join()?;
        writer.DetachStream()?;
        input.Seek(0)?;
        PdfDocument::LoadFromStreamAsync(&input)?.join()?
    };
    let page = doc.GetPage(index)?;
    let stream = InMemoryRandomAccessStream::new()?;
    let options = PdfPageRenderOptions::new()?;
    let size = page.Size()?;
    let ratio = (1200.0 / size.Width).min(1700.0 / size.Height);
    options.SetDestinationWidth((size.Width * ratio).max(1.) as u32)?;
    options.SetDestinationHeight((size.Height * ratio).max(1.) as u32)?;
    page.RenderWithOptionsToStreamAsync(&stream, &options)?
        .join()?;
    let len = stream.Size()? as u32;
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    reader.LoadAsync(len)?.join()?;
    let mut bytes = vec![0; len as usize];
    reader.ReadBytes(&mut bytes)?;
    page.Close()?;
    Ok((bytes, doc.PageCount()?))
}

pub fn render(bytes: &[u8], page: u32) -> Option<(Vec<u8>, u32)> {
    std::thread::scope(|s| {
        s.spawn(|| unsafe {
            RoInitialize(RO_INIT_MULTITHREADED).ok()?;
            let result = pdf_page(bytes, page).ok();
            RoUninitialize();
            result
        })
        .join()
        .ok()
        .flatten()
    })
}
