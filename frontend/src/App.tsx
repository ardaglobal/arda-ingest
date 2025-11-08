import { BrowserRouter, Routes, Route } from 'react-router-dom';
import UploadPage from './pages/UploadPage';
import DocumentPage from './pages/DocumentPage';

function App() {
  return (
    <BrowserRouter>
      <Routes>
        <Route path="/" element={<UploadPage />} />
        <Route path="/document/:id" element={<DocumentPage />} />
      </Routes>
    </BrowserRouter>
  );
}

export default App;
