//! Hardware video preview, with audio and the playhead driven by one playback clock.
use super::*;
use smooth_platform::image::Pixels;
use windows::{Media::Playback::MediaPlayer, Storage::StorageFile, Win32::Graphics::Dxgi::Common::*};
pub struct Player {
    player: MediaPlayer,
    ctx: ID3D11DeviceContext,
    surface: IDirect3DSurface,
    texture: ID3D11Texture2D,
    staging: ID3D11Texture2D,
}
impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.player.Close();
    }
}
impl Player {
    pub fn open(path: &Path) -> Result<Self> {
        let player = MediaPlayer::new()?;
        player.SetAutoPlay(false)?;
        player.SetIsVideoFrameServerEnabled(true)?;
        let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.join()?;
        player.SetSource(&MediaSource::CreateFromStorageFile(&file)?)?;
        unsafe {
            let (mut dev, mut ctx) = (None, None);
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx))?;
            let dev = dev.unwrap();
            let desc = D3D11_TEXTURE2D_DESC {
                Width: 960,
                Height: 540,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
                ..Default::default()
            };
            let mut texture = None;
            dev.CreateTexture2D(&desc, None, Some(&mut texture))?;
            let texture = texture.unwrap();
            let surface = CreateDirect3D11SurfaceFromDXGISurface(&texture.cast::<IDXGISurface>()?)?.cast()?;
            let mut staging = None;
            dev.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..desc }, None, Some(&mut staging))?;
            Ok(Self { player, ctx: ctx.unwrap(), surface, texture, staging: staging.unwrap() })
        }
    }
    pub fn play(&self, position: i64, mute: bool) -> Result<()> {
        self.player.SetIsMuted(mute)?;
        self.player.PlaybackSession()?.SetPosition(TimeSpan { Duration: position })?;
        self.player.Play()
    }
    pub fn pause(&self) {
        let _ = self.player.Pause();
    }
    pub fn position(&self) -> Result<i64> {
        Ok(self.player.PlaybackSession()?.Position()?.Duration)
    }
    pub fn read(&self, p: &mut Pixels) -> Result<()> {
        self.player.CopyFrameToVideoSurface(&self.surface)?;
        unsafe {
            self.ctx.CopyResource(&self.staging, &self.texture);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            p.w = 960;
            p.h = 540;
            p.bgra.resize(960 * 540 * 4, 0);
            for (i, row) in p.bgra.chunks_exact_mut(960 * 4).enumerate() {
                std::ptr::copy_nonoverlapping(mapped.pData.cast::<u8>().add(i * mapped.RowPitch as usize), row.as_mut_ptr(), row.len());
            }
            self.ctx.Unmap(&self.staging, 0);
        }
        Ok(())
    }
}
